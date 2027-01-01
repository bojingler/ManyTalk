"""Tests for tools/plugin_check.py, the check of the Claude Code plugin ``manytalk`` (ADR-035 H.5;
slice WS-CC1): the repository's own plugin through the checks that need no binary, and a small
plugin in a temporary tree through every check, against a stand-in for the ``manytalk`` binary
(a Python script answering ``mcp --list-tools``, ``run --eval``, ``mcp --project``, ``inspect``
and ``build`` from a table) — the plugin passing, and each failure the check must report. The
``claude plugin validate`` step is tested with a stand-in ``claude`` on ``PATH``: skipped without
``MT_PLUGIN_VALIDATE=1``, run over the marketplace and the plugin with it. No test runs the real
``claude``."""

from __future__ import annotations

import contextlib
import io
import json
import os
import stat
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from helpers import REPO

import plugin_check

WINDOWS = os.name == "nt"
PREFIX = "mcp__plugin_manytalk_image__"
ARGS = ["mcp", "--project", "${CLAUDE_PROJECT_DIR}", "--watch", "${user_config.watch}",
        "--browser", "${user_config.browser}", "--writer", "${user_config.writer}"]

LISTING = [
    {"name": "image_info", "title": "Image information", "description": "What this image is.",
     "annotations": {"readOnlyHint": True, "idempotentHint": True, "destructiveHint": False,
                     "openWorldHint": False},
     "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False}},
    {"name": "save_method", "title": "Save a method", "description": "Compile and save a method.",
     "annotations": {"readOnlyHint": False, "idempotentHint": True, "destructiveHint": True,
                     "openWorldHint": False},
     "inputSchema": {"type": "object", "required": ["class", "source"],
                     "properties": {"source": {"type": "string", "description": "The source."},
                                    "class": {"type": "string", "description": "The class."},
                                    "epoch": {"type": "integer", "description": "The epoch."}}}},
    {"name": "export_tonel", "title": "Export Tonel", "description": "A class's text.",
     "annotations": {"readOnlyHint": True, "idempotentHint": True, "destructiveHint": False,
                     "openWorldHint": False},
     "_meta": {"anthropic/maxResultSizeChars": 200000},
     "inputSchema": {"type": "object", "properties": {
         "class": {"type": "string", "description": "A class name."}}}},
]
INSTRUCTIONS = ("This server is a live ManyTalk image of the application project PluginCheck. "
                "With the ManyTalk plugin, use the manytalk:workflow skill first. Toolset 1.")

# The stand-in binary: its answers come from the JSON file PLUGIN_CHECK_STUB names.
STUB = textwrap.dedent('''
    import json, os, sys
    from pathlib import Path
    config = json.loads(Path(os.environ["PLUGIN_CHECK_STUB"]).read_text(encoding="utf-8"))
    args = sys.argv[1:]
    if args[:2] == ["mcp", "--list-tools"]:
        for definition in config["listing"]:
            print(json.dumps(definition))
        sys.exit(0)
    if args[:1] == ["run"]:
        source = args[args.index("--eval") + 1]
        status, out, err = config["evals"].get(source, [1, "", "unknown doit " + source])
        sys.stdout.write(out)
        sys.stderr.write(err)
        sys.exit(status)
    if args[:2] == ["mcp", "--project"]:
        for line in sys.stdin:
            message = json.loads(line)
            if "id" not in message:
                continue
            if message["method"] == "initialize":
                result = {"instructions": config["instructions"],
                          "serverInfo": {"name": "manytalk", "version": config["version"]}}
            elif message["method"] == "resources/list":
                result = {"resources": [{"uri": "manytalk://image", "name": "image",
                                         "description": "What image_info answers."}]}
            elif message["method"] == "tools/call":
                name, arguments = message["params"]["name"], message["params"]["arguments"]
                text = config["calls"].get(name, "") + arguments.get("workspace", "")
                result = {"content": [{"type": "text", "text": text}],
                          "structuredContent": {"workspace": "w1"}}
            else:
                result = {"resourceTemplates": [{"uriTemplate": "manytalk://class/{name}",
                                                 "name": "class", "title": "A class's text"}]}
            print(json.dumps({"jsonrpc": "2.0", "id": message["id"], "result": result}), flush=True)
        sys.exit(0)
    if args[:1] == ["inspect"]:
        broken = any("BROKEN" in p.read_text(encoding="utf-8")
                     for p in Path(args[1]).rglob("*.st"))
        sys.exit(1 if broken else 0)
    if args[:2] == ["build", "--project"]:
        sys.exit(0 if (Path(args[2]) / "project.st").is_file() else 1)
    if args[:1] == ["build"]:
        Path(args[args.index("-o") + 1]).write_text("image", encoding="utf-8")
        sys.exit(0)
    sys.exit(2)
''').lstrip("\n")

SKILL = textwrap.dedent('''
    ---
    name: {name}
    description: >-
      What {name} teaches, front-loaded. Use when it fits.
    {extra}---

    # {name}

    Use `save_method` through the tools; see [the details](references/details.md).

    ```smalltalk run
    3 + 4
    "=> 7"
    ```
''').lstrip("\n")

GRADER = "---\ntype: tool_used\ntool: Skill\ninput_match: '\"skill\"'\n---\n"


class Fixture:
    """A tree with a small plugin that passes every check, and the stand-in's table."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.write("Cargo.toml", '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.6.0"\n')
        self.write(".gitignore", "# Claude Code artifacts (decision D7)\n.claude/\n.remember/\n"
                                 "CLAUDE.md\nplans/\n\n# Build outputs\n/target/\n")
        self.write("claude-code/.claude-plugin/marketplace.json", json.dumps({
            "name": "manytalk", "owner": {"name": "ManyTalk"}, "version": "0.6.0",
            "plugins": [{"name": "manytalk", "source": "./plugins/manytalk"}]}))
        self.write("claude-code/plugins/manytalk/.claude-plugin/plugin.json", json.dumps({
            "name": "manytalk", "version": "0.6.0", "description": "The plugin.",
            "author": {"name": "ManyTalk"},
            "userConfig": {"manytalk": {"type": "string", "title": "The binary",
                                        "description": "The binary.", "default": "manytalk"},
                           "watch": {"type": "string", "title": "Watch",
                                     "description": "on or off.", "default": "off"},
                           "browser": {"type": "string", "title": "Browser",
                                       "description": "on or off.", "default": "off"},
                           "writer": {"type": "string", "title": "Writer",
                                      "description": "A name, or the word session.",
                                      "default": "ClaudeMCP"}}}))
        self.write("claude-code/plugins/manytalk/.mcp.json", json.dumps({"mcpServers": {"image": {
            "command": "${user_config.manytalk}",
            "args": ARGS, "timeout": 1560000}}}))
        read_only = "".join(f"  - {PREFIX}{name}\n" for name in ("image_info", "export_tonel"))
        for name in plugin_check.SKILLS:
            extra = f"allowed-tools:\n{read_only}" if name == "workflow" else ""
            text = SKILL.format(name=name, extra=extra)
            if name == "workflow":
                text += "\nEvery tool: [references/tools.md](references/tools.md).\n"
            self.write(f"{plugin_check.SKILLS_DIR.as_posix()}/{name}/SKILL.md", text)
            self.write(f"{plugin_check.SKILLS_DIR.as_posix()}/{name}/references/details.md",
                       f"# Details\n\nThe `export_tonel` tool.\n")
        self.write("docs/use/claude-code.md", "# The plugin\n\nCall `image_info` first.\n")
        self.write("docs/use/claude-code/tools.md", REFERENCE)
        self.write("docs/use/claude-code/permissions.md", PERMISSIONS)
        self.write(plugin_check.ERROR_SOURCES[0], SENDS)
        evals = plugin_check.EVALS_DIR.as_posix()
        self.write(f"{evals}/first-case/prompt.md", "---\ntags: [mock]\nmax_turns: 10\n---\n\n"
                                                    "Add a method.\n")
        self.write(f"{evals}/first-case/case.yaml", 'schema_version: "1.1"\nname: first-case\n'
                                                    "context:\n  scaffold_script: scratch-project.sh\n")
        self.write(f"{evals}/first-case/graders/skill.md", GRADER)
        self.write(f"{evals}/first-case/graders/saved.md",
                   f"---\ntype: tool_used\ntool: {PREFIX}save_method\n---\n")
        self.write(f"{evals}/mocks/image/image_info.md", '{"release": "0.6.0"}\n')
        self.write(f"{evals}/mocks/image/_server.md", "---\ntype: agent\ntools: [save_method]\n---\n\n"
                   f"Answer as the image.\n\n{plugin_check.SOURCES_BEGIN}\n{plugin_check.SOURCES_END}\n")
        self.write("examples/shapes/project.st", "Project { #name : 'Shapes' }\n")
        self.write("examples/shapes/src/Shapes/package.st", "Package { #name : #Shapes }\n")
        self.write("corpus/Kernel-Objects/package.st", "Package { #name : #'Kernel-Objects' }\n")
        self.stub = self.write("stub/manytalk.py", STUB)
        self.config = {"listing": LISTING, "instructions": INSTRUCTIONS, "version": "0.6.0",
                       "calls": {},
                       "evals": {"3 + 4": [0, "7\n", ""],
                                 "McpEndpoint stdioTimeoutMaximum": [0, "1500\n", ""]}}
        self.save_config()

    def write(self, rel: str, text: str) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        return path

    def save_config(self) -> None:
        self.write("stub/config.json", json.dumps(self.config))

    def check(self, *extra: str) -> tuple[int, str]:
        out = io.StringIO()
        environ = {"PLUGIN_CHECK_STUB": str(self.root / "stub" / "config.json")}
        with mock.patch.dict(os.environ, environ), contextlib.redirect_stdout(out), \
                contextlib.redirect_stderr(out):
            status = plugin_check.main(["--root", str(self.root), "--manytalk", str(self.stub),
                                        "--kernel", str(self.root / "corpus"), "--jobs", "2",
                                        *extra])
        return status, out.getvalue()

    def generate(self) -> None:
        status, out = self.check("--write")
        assert "generated: written" in out, out


# A reference for people (docs/use/claude-code/tools.md) as its writer leaves it: the regions are empty.
REFERENCE = ("# The tools\n\n### `image_info`\n\nWhat runs here.\n\n<!-- tool: image_info -->\n<!-- /tool -->\n\n"
             "**It answers** `release`.\n\n### `save_method`\n\n<!-- tool: save_method -->\n<!-- /tool -->\n\n"
             "### `export_tonel`\n\n<!-- tool: export_tonel -->\n<!-- /tool -->\n\n## Resources\n\n"
             "<!-- resources -->\n<!-- /resources -->\n\n## Errors\n\n| Word | Meaning |\n|---|---|\n"
             "| `stale` | changed |\n| `conflict`, `filesChanged` | on disk |\n\nThe end.\n")
PERMISSIONS = ("# Permissions\n\n<!-- allow: what only reads -->\n\n```json\n" + PREFIX + "image_info\n" + PREFIX
               + "export_tonel\n```\n\n<!-- /allow -->\n")
SENDS = ("McpEndpoint >> a [\n\t^ self fail: aCall tag: 'stale' text: 'x'\n]\n\n"
         "McpEndpoint >> b [\n\t^ Dictionary new at: 'tag' put: 'filesChanged'; yourself\n]\n\n"
         "McpEndpoint >> c [\n\tself replyError: id tag: 'conflict' text: 'x'.\n\tself fail: aCall tag: aTag text: 'x'\n]\n")


class RepeatedExampleTest(unittest.TestCase):
    """An example whose answer depends on the order of its processes: most runs show the answer."""

    class Binary:
        """Answers ``7``, but ``other`` in one of the runs."""

        def __init__(self, other_in: int, other: str) -> None:
            self.runs, self.other_in, self.other = 0, other_in, other

        def run(self, *_args, **_keywords) -> subprocess.CompletedProcess:
            self.runs += 1
            printed = self.other if self.runs == self.other_in else "7"
            return subprocess.CompletedProcess([], 0, printed + "\n", "")

    def problem(self, binary: "RepeatedExampleTest.Binary", times: int) -> str | None:
        example = plugin_check.Example("SKILL.md", 3, "run", "3 + 4", ["7"])
        return plugin_check.run_example(binary, Path("image"), example, Path("scratch"), times)

    def test_the_run_that_differs_is_named_and_ends_the_runs(self) -> None:
        binary = self.Binary(5, "8")
        self.assertIsNone(self.problem(binary, 4))
        binary = self.Binary(5, "8")
        self.assertEqual(self.problem(binary, 20),
                         "SKILL.md:3: printed ['8'], the example shows ['7'] (run 5 of 20)")
        self.assertEqual(binary.runs, 5)

    def test_one_run_is_reported_as_before(self) -> None:
        self.assertEqual(self.problem(self.Binary(1, "8"), 1),
                         "SKILL.md:3: printed ['8'], the example shows ['7']")


class PluginCheckTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmp.name)
        self.fixture = Fixture(self.tmp)
        self.environ = mock.patch.dict(os.environ)
        self.environ.start()
        os.environ.pop("MT_PLUGIN_VALIDATE", None)

    def tearDown(self) -> None:
        self.environ.stop()
        self._tmp.cleanup()

    def assertFails(self, needle: str, *extra: str) -> str:
        status, out = self.fixture.check(*extra)
        self.assertEqual(status, 1, out)
        self.assertIn(needle, out)
        return out

    # --- The repository's own plugin ---------------------------------------------------------

    def test_the_repositorys_plugin_passes_the_static_checks(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            status = plugin_check.main(["--root", str(REPO), "--static"])
        self.assertEqual(status, 0, out.getvalue())
        self.assertIn("plugin_check: validate: skipped", out.getvalue())

    def test_the_repositorys_workflow_skill_grants_read_only_tools_alone(self):
        text = (REPO / plugin_check.SKILLS_DIR / "workflow" / "SKILL.md").read_text(encoding="utf-8")
        front, _ = plugin_check.parse_front_matter(text)
        listing = json.loads((REPO / plugin_check.TOOLS_JSON).read_text(encoding="utf-8"))["tools"]
        read_only = {PREFIX + d["name"] for d in listing if d["annotations"].get("readOnlyHint")}
        self.assertEqual(set(front["allowed-tools"]), read_only)
        self.assertNotIn(PREFIX + "evaluate", front["allowed-tools"])

    # --- A fixture plugin --------------------------------------------------------------------

    def test_a_complete_plugin_passes_every_check(self):
        self.fixture.generate()
        status, out = self.fixture.check()
        self.assertEqual(status, 0, out)
        for check in ("manifests", "layout", "skills", "instructions", "generated", "tools",
                      "examples", "scratch", "evals"):
            self.assertIn(f"plugin_check: {check}: ok", out)
        self.assertIn("plugin_check: validate: skipped: MT_PLUGIN_VALIDATE=1", out)
        tools_md = (self.tmp / plugin_check.TOOLS_MD).read_text(encoding="utf-8")
        self.assertIn("| `save_method` | `class`, `source`, `epoch`? | destructive, idempotent |",
                      tools_md)
        self.assertIn("- Its result may hold up to 200000 characters", tools_md)
        self.assertIn("| `manytalk://class/{name}` | class | A class's text |", tools_md)
        page = (self.tmp / plugin_check.REFERENCE).read_text(encoding="utf-8")
        self.assertIn("### `save_method`\n\n<!-- tool: save_method -->\n*destructive, idempotent*\n\n"
                      "- `class` (string, required): The class.\n- `source` (string, required): The source.\n"
                      "- `epoch` (integer): The epoch.\n\n<!-- /tool -->", page)
        self.assertIn("<!-- tool: image_info -->\n*read-only, idempotent*\n\n<!-- /tool -->", page)
        self.assertIn("- The answer may have up to 200000 characters.", page)
        self.assertIn("| `manytalk://class/{name}` | A class's text |", page)
        self.assertIn("<!-- /tool -->\n\n**It answers** `release`.", page)
        self.assertTrue(page.endswith("on disk |\n\nThe end.\n"))
        tools = json.loads((self.tmp / plugin_check.TOOLS_JSON).read_text(encoding="utf-8"))
        self.assertEqual([d["name"] for d in tools["tools"]], ["image_info", "save_method",
                                                                "export_tonel"])
        script = (self.tmp / plugin_check.SCAFFOLD).read_text(encoding="utf-8")
        self.assertIn("cat > 'src/Shapes/package.st' <<'MANYTALK_EOF'", script)
        case_copy = self.tmp / plugin_check.EVALS_DIR / "first-case" / "scratch-project.sh"
        self.assertEqual(case_copy.read_text(encoding="utf-8"), script)
        server = (self.tmp / plugin_check.SERVER_MOCK).read_text(encoding="utf-8")
        self.assertIn("### `src/Shapes/package.st`", server)

    def test_without_the_binary_the_check_says_so(self):
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            status = plugin_check.main(["--root", str(self.tmp), "--manytalk",
                                        str(self.tmp / "missing" / "manytalk")])
        self.assertEqual(status, 2)
        self.assertIn("no manytalk binary at", err.getvalue())

    def test_a_version_other_than_the_workspaces_fails(self):
        self.fixture.generate()
        self.fixture.write("Cargo.toml", '[workspace.package]\nversion = "0.7.0"\n')
        self.fixture.config["version"] = "0.7.0"
        self.fixture.save_config()
        out = self.assertFails("version '0.6.0', not the workspace's '0.7.0'")
        self.assertIn("marketplace.json", out)
        self.assertIn("plugin.json", out)

    def test_a_timeout_outside_the_bounds_fails(self):
        self.fixture.generate()
        self.fixture.write("claude-code/plugins/manytalk/.mcp.json", json.dumps({"mcpServers": {
            "image": {"command": "${user_config.manytalk}",
                      "args": ARGS,
                      "timeout": 1500000}}}))
        self.assertFails("must exceed the image's stdio bound of a call, 1500 s")

    def test_the_server_without_the_watch_argument_fails(self):
        # Slice WS-MV3: the plugin's watch option reaches the image as --watch.
        self.fixture.generate()
        self.fixture.write("claude-code/plugins/manytalk/.mcp.json", json.dumps({"mcpServers": {
            "image": {"command": "${user_config.manytalk}",
                      "args": ["mcp", "--project", "${CLAUDE_PROJECT_DIR}"], "timeout": 1560000}}}))
        self.assertFails("args ['mcp', '--project', '${CLAUDE_PROJECT_DIR}'], not")

    def test_the_browser_option_and_its_argument(self):
        # Slice WS-CC3: the option browser, off by default, reaches the image as --browser; a
        # plugin without it, with another default or without the argument fails.
        self.fixture.generate()
        path = self.fixture.root / "claude-code/plugins/manytalk/.claude-plugin/plugin.json"
        plugin = json.loads(path.read_text(encoding="utf-8"))
        plugin["userConfig"]["browser"]["default"] = "on"
        path.write_text(json.dumps(plugin), encoding="utf-8")
        self.assertFails("userConfig.browser.default must be 'off'")
        del plugin["userConfig"]["browser"]
        path.write_text(json.dumps(plugin), encoding="utf-8")
        self.assertFails("the browser tools, slice WS-CC3")
        self.fixture.generate()
        self.fixture.write("claude-code/plugins/manytalk/.mcp.json", json.dumps({"mcpServers": {
            "image": {"command": "${user_config.manytalk}", "args": ARGS[:5],
                      "timeout": 1560000}}}))
        self.assertFails("args ['mcp', '--project', '${CLAUDE_PROJECT_DIR}', '--watch', "
                         "'${user_config.watch}'], not")

    def test_the_writer_option_and_its_argument(self):
        # Slice WS-MV8 (D146): the option writer, ClaudeMCP by default, reaches the image as
        # --writer; a plugin without it, with another default or without the argument fails.
        self.fixture.generate()
        path = self.fixture.root / "claude-code/plugins/manytalk/.claude-plugin/plugin.json"
        plugin = json.loads(path.read_text(encoding="utf-8"))
        plugin["userConfig"]["writer"]["default"] = ""
        path.write_text(json.dumps(plugin), encoding="utf-8")
        self.assertFails("userConfig.writer.default must be 'ClaudeMCP'")
        # The review's m1: the text names the word for a writer per session.
        plugin["userConfig"]["writer"]["default"] = "ClaudeMCP"
        plugin["userConfig"]["writer"]["description"] = "A name; empty for one per session."
        path.write_text(json.dumps(plugin), encoding="utf-8")
        self.assertFails("userConfig.writer.description must name 'the word session'")
        del plugin["userConfig"]["writer"]
        path.write_text(json.dumps(plugin), encoding="utf-8")
        self.assertFails("the writer name, D146")
        self.fixture.generate()
        self.fixture.write("claude-code/plugins/manytalk/.mcp.json", json.dumps({"mcpServers": {
            "image": {"command": "${user_config.manytalk}", "args": ARGS[:7],
                      "timeout": 1560000}}}))
        self.assertFails("'--browser', '${user_config.browser}'], not")

    def test_an_undeclared_user_config_option_fails(self):
        self.fixture.generate()
        self.fixture.write("claude-code/plugins/manytalk/.mcp.json", json.dumps({"mcpServers": {
            "image": {"command": "${user_config.binary}",
                      "args": ARGS, "timeout": 1560000}}}))
        self.assertFails("${user_config.binary} names no userConfig option")

    def test_a_file_a_guard_entry_names_fails(self):
        self.fixture.generate()
        self.fixture.write("claude-code/plugins/manytalk/CLAUDE.md", "# no\n")
        self.fixture.write("claude-code/plugins/manytalk/skills/workflow/.claude/settings.json", "{}")
        out = self.assertFails("a guard entry of .gitignore names 'CLAUDE.md'")
        self.assertIn("names '.claude'", out)

    def test_a_long_skill_and_a_long_description_fail(self):
        self.fixture.generate()
        path = self.tmp / plugin_check.SKILLS_DIR / "language" / "SKILL.md"
        path.write_text(path.read_text(encoding="utf-8") + "line\n" * 500, encoding="utf-8")
        long = "x" * 1600
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/testing/SKILL.md",
                           SKILL.format(name="testing", extra="").replace(
                               "What testing teaches, front-loaded. Use when it fits.", long))
        out = self.assertFails("lines; a SKILL.md stays under 500")
        self.assertIn("the listing cuts at 1536", out)

    def test_a_skill_named_otherwise_and_an_unlinked_reference_fail(self):
        self.fixture.generate()
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/converting/SKILL.md",
                           SKILL.format(name="convert", extra=""))
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/diagnostics/references/more.md",
                           "# More\n")
        out = self.assertFails("name 'convert', not its directory's 'converting'")
        self.assertIn("references/more.md is not linked from it", out)

    def test_the_workflow_skills_allowed_tools_must_be_the_read_only_tools(self):
        self.fixture.generate()
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/workflow/SKILL.md",
                           SKILL.format(name="workflow",
                                        extra=f"allowed-tools: {PREFIX}image_info "
                                              f"{PREFIX}save_method\n"))
        out = self.assertFails("allowed-tools must be the image's read-only tools")
        self.assertIn("missing ['mcp__plugin_manytalk_image__export_tonel']", out)
        self.assertIn("extra ['mcp__plugin_manytalk_image__save_method']", out)

    def test_a_tool_the_image_lacks_fails_wherever_it_is_named(self):
        self.fixture.generate()
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/testing/references/details.md",
                           "# Details\n\nCall `run_all_tests`, then `mcp__plugin_manytalk_image__"
                           "load_sources`.\n\n```text\nnot_a_tool inside a block\n```\n")
        self.fixture.write("docs/use/claude-code.md", "# The plugin\n\nNo `user_config` here, "
                                                  "but `old_tool` is gone.\n")
        self.fixture.write(f"{plugin_check.EVALS_DIR.as_posix()}/mocks/image/load_sources.md", "x\n")
        out = self.assertFails("names the tool 'run_all_tests'")
        self.assertIn("names the tool 'load_sources'", out)
        self.assertIn("docs/use/claude-code.md:3: names the tool 'old_tool'", out)
        self.assertIn("mocks 'load_sources'", out)
        self.assertNotIn("not_a_tool", out)
        self.assertNotIn("'user_config'", out)

    def test_the_hooks_and_commands_name_the_images_tools(self):
        # Slice WS-RJ1 (ADR-035 J.5, J.7): a hook of type mcp_tool calls the plugin's server, a
        # tool of the table with its own arguments, within 5 seconds; a command names tools of
        # the table.
        self.fixture.generate()
        hooks = f"{plugin_check.PLUGIN_DIR.as_posix()}/hooks/hooks.json"
        good = {"hooks": {"Stop": [{"hooks": [{"type": "mcp_tool",
                                               "server": "plugin:manytalk:image",
                                               "tool": "save_method",
                                               "input": {"class": "Object"}, "timeout": 5}]}],
                          "UserPromptSubmit": [{"hooks": [{"type": "command",
                                                           "command": "true"}]}]}}
        self.fixture.write(hooks, json.dumps(good))
        self.fixture.write(f"{plugin_check.PLUGIN_DIR.as_posix()}/commands/act.md",
                           "---\ndescription: Act.\n---\n\nCall `image_info`.\n")
        status, out = self.fixture.check()
        self.assertEqual(status, 0, out)
        bad = {"hooks": {"Stop": [{"hooks": [
            {"type": "mcp_tool", "server": "plugin:other:image", "tool": "checkpoint",
             "input": {}, "timeout": 5},
            {"type": "mcp_tool", "server": "plugin:manytalk:image", "tool": "save_method",
             "input": {"colour": "red"}, "timeout": 30}]}]}}
        self.fixture.write(hooks, json.dumps(bad))
        self.fixture.write(f"{plugin_check.PLUGIN_DIR.as_posix()}/commands/act.md",
                           "---\ndescription: Act.\n---\n\nCall `mcp__plugin_manytalk_image__"
                           "rewind_all`.\n")
        out = self.assertFails("calls the server 'plugin:other:image'")
        self.assertIn("names the tool 'checkpoint'", out)
        self.assertIn("passes ['colour'] to 'save_method'", out)
        self.assertIn("its timeout 30 is not within J.5's 5 seconds", out)
        self.assertIn("commands/act.md:5: names the tool 'rewind_all'", out)
        self.fixture.write(hooks, "{not json")
        self.assertFails("hooks.json: does not read as JSON")

    def test_a_stale_tools_md_fails_until_it_is_written(self):
        self.fixture.generate()
        changed = json.loads(json.dumps(LISTING))
        changed[1]["description"] = "Compile a method, install it and write it to the files."
        changed[1]["title"] = "Save and write a method"
        self.fixture.config["listing"] = changed
        self.fixture.save_config()
        out = self.assertFails("tools.md: not the rendering of the image's table")
        self.assertIn("_tools.json: not the rendering", out)
        self.assertNotIn("claude-code/tools.md: a region", out)  # a title and a description are the skill's alone
        changed[1]["inputSchema"]["properties"]["epoch"]["description"] = "The last epoch."
        self.fixture.config["listing"] = changed
        self.fixture.save_config()
        self.assertFails("docs/use/claude-code/tools.md: a region is not the rendering")
        self.fixture.generate()
        status, out = self.fixture.check()
        self.assertEqual(status, 0, out)

    def test_a_reference_that_lacks_a_tool_or_names_another_fails(self):
        self.fixture.generate()
        page = (self.tmp / plugin_check.REFERENCE).read_text(encoding="utf-8")
        name = plugin_check.REFERENCE.as_posix()
        self.fixture.write(name, page.replace("tool: save_method", "tool: save_all"))
        out = self.assertFails(f"{name}: the tool 'save_method' has no region")
        self.assertIn(f"{name}: a region names 'save_all', which the image's table lacks", out)
        self.fixture.write(name, page.replace("### `export_tonel`", "### `export`"))
        self.assertFails(f"{name}: the region of 'export_tonel' does not stand under its heading")
        self.fixture.write(name, page.replace("<!-- resources -->", ""))
        self.assertFails(f"{name}: the comments of its resources are missing")
        status, out = self.fixture.check("--write")
        self.assertEqual(status, 1, out)
        (self.tmp / plugin_check.REFERENCE).unlink()
        out = self.assertFails(f"{name}: missing: the page for people that lists the tools")
        self.assertNotIn("generated: ok", out)

    def test_the_reference_names_every_error_that_the_endpoint_sends(self):
        self.fixture.generate()
        self.fixture.write(plugin_check.ERROR_SOURCES[0], SENDS.replace("'stale'", "'refused'"))
        out = self.assertFails("docs/use/claude-code/tools.md: the error 'refused' is not in its table")
        self.assertIn("docs/use/claude-code/tools.md: nothing sends the error 'stale'", out)

    def test_the_list_to_allow_is_what_only_reads(self):
        self.fixture.generate()
        name = plugin_check.PERMISSIONS.as_posix()
        self.fixture.write(name, PERMISSIONS.replace("export_tonel", "save_method"))
        out = self.assertFails(f"{name}: its list of allowed tools lacks ['export_tonel']")
        self.assertIn(f"{name}: its list of allowed tools has beside the reading ones ['save_method']", out)
        self.fixture.write(name, "# Permissions\n")
        self.assertFails(f"{name}: missing, or without its list of allowed tools")

    def test_a_tool_removed_from_the_image_fails_the_skills_that_name_it(self):
        self.fixture.generate()
        self.fixture.config["listing"] = LISTING[:2]
        self.fixture.save_config()
        self.fixture.check("--write")  # writes what it can: the reference's section is a person's to remove
        out = self.assertFails("names the tool 'export_tonel', which the image's table lacks")
        self.assertIn("docs/use/claude-code/tools.md: a region names 'export_tonel'", out)
        self.assertIn("allowed-tools must be the image's read-only tools", out)

    def test_an_example_that_prints_something_else_fails(self):
        self.fixture.generate()
        self.fixture.config["evals"]["3 + 4"] = [0, "8\n", ""]
        self.fixture.save_config()
        self.assertFails("printed ['8'], the example shows ['7']")

    def test_refused_and_tonel_examples(self):
        self.fixture.generate()
        body = textwrap.dedent('''
            # Details

            ```smalltalk refused
            | x | x := 1. x := 2
            "=> is assigned more than once"
            ```

            ```smalltalk refused
            3 + 4
            "=> anything"
            ```

            ```tonel
            Class {
            	#name : #Fine,
            	#superclass : #IdentityObject
            }
            ```

            ```tonel
            Class { BROKEN
            ```

            ```smalltalk run
            ""Hello"" , ""World""
            "=> 'say ""hi""'"
            ```
        ''').lstrip("\n")
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/language/references/details.md",
                           body)
        self.fixture.config["evals"]["| x | x := 1. x := 2"] = [
            1, "", "1:15: `x` is assigned more than once, but …\n"]
        self.fixture.config["evals"]['""Hello"" , ""World""'] = [0, "'say \"hi\"'\n", ""]
        self.fixture.save_config()
        out = self.assertFails("evaluated (exit 0, '7'); the example shows it refused")
        self.assertIn("the Tonel example does not read", out)
        self.assertEqual(out.count("details.md:"), 2, out)

    def test_examples_of_tool_calls(self):
        self.fixture.generate()
        details = f"{plugin_check.SKILLS_DIR.as_posix()}/workflow/references/details.md"
        example = ('# Details\n\n```tools run\nsave_method {"source": "a ^ 1"}\n=> the first line\n'
                   '=>   the th…\nexport_tonel {}\n=> w1\n```\n')
        self.fixture.write(details, example)
        self.fixture.config["calls"] = {"save_method": "the first line\nthe second\n  the third\n"}
        self.fixture.save_config()
        status, out = self.fixture.check()
        self.assertEqual(status, 0, out)
        self.assertIn("1 of tool calls", out)
        # In their order, and each call given the workspace.
        self.fixture.config["calls"] = {"save_method": "  the third\nthe first line\n"}
        self.fixture.save_config()
        self.assertFails("which lacks '  the th…'")
        self.fixture.write(details, "# Details\n\n```tools run\nsave_method\n=> a\n```\n")
        self.assertFails("'save_method' is no call")
        self.fixture.write(details, "# Details\n\n```tools run\nsave_method {}\n```\n")
        self.assertFails("shows no `=> ` line")

    def test_an_example_without_a_result_fails(self):
        self.fixture.generate()
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/language/references/details.md",
                           "# Details\n\n```smalltalk run\n3 + 4\n```\n")
        self.assertFails("shows no \"=> …\" line")

    def test_instructions_over_the_bound_cut_or_without_the_workflow_skill_fail(self):
        self.fixture.generate()
        self.fixture.config["instructions"] = "x" * 1600 + " Toolset 1."
        self.fixture.save_config()
        out = self.assertFails("E.9's bound is 1500")
        self.assertIn("do not name the manytalk:workflow skill", out)
        self.fixture.config["instructions"] = INSTRUCTIONS.replace(" Toolset 1.", " Tool")
        self.fixture.save_config()
        self.assertFails("do not end with their toolset")
        self.fixture.config["instructions"] = INSTRUCTIONS.replace("workflow", "setup")
        self.fixture.save_config()
        self.assertFails("name the skill manytalk:setup, which the plugin lacks")

    def test_an_eval_case_without_a_grader_or_with_an_unknown_type_fails(self):
        self.fixture.generate()
        evals = plugin_check.EVALS_DIR.as_posix()
        self.fixture.write(f"{evals}/second-case/prompt.md", "---\nturns: 3\n---\n\nHello.\n")
        self.fixture.write(f"{evals}/first-case/graders/odd.md", "---\ntype: script\n---\n")
        out = self.assertFails("second-case: no grader")
        self.assertIn("unknown front matter keys ['turns']", out)
        self.assertIn("type 'script' is not one of", out)

    def test_a_case_copy_of_the_scratch_script_that_differs_fails(self):
        self.fixture.generate()
        copy = self.tmp / plugin_check.EVALS_DIR / "first-case" / "scratch-project.sh"
        copy.write_text(copy.read_text(encoding="utf-8") + "echo edited\n", encoding="utf-8")
        self.assertFails("first-case/scratch-project.sh: not the rendering of examples/shapes")
        self.fixture.write("examples/shapes/src/Shapes/Extra.class.st", "Class { #name : #Extra }\n")
        self.fixture.generate()
        self.assertIn("Extra.class.st", copy.read_text(encoding="utf-8"))

    def test_the_scratch_files_are_in_posixs_order_on_windows_too(self):
        # 0.6.0's Windows release gate: Windows' paths compare case-insensitively, and a plain
        # sorted() put package.st before Rect.class.st there, so every rendering of the scratch
        # project differed from the committed one. The order is POSIX's on every platform.
        from pathlib import PurePosixPath, PureWindowsPath
        names = ["src/Shapes/package.st", "src/Shapes/Rect.class.st", "src/Shapes-Tests/x.st",
                 "src/Shapes/Square.class.st", "project.st", "README.md"]
        expected = [str(p) for p in sorted(PurePosixPath(n) for n in names)]
        base = PureWindowsPath("C:/repo/examples/shapes")
        ordered = plugin_check.posix_order([base / PureWindowsPath(n) for n in names], base)
        self.assertEqual([path.relative_to(base).as_posix() for path in ordered], expected)
        windows = sorted(base / PureWindowsPath(n) for n in names)
        self.assertNotEqual([path.relative_to(base).as_posix() for path in windows], expected,
                            "Windows' own order differs, which the test needs to mean anything")
        self.assertEqual(plugin_check.posix_order(
            [PurePosixPath("/r") / n for n in names], PurePosixPath("/r")),
            [PurePosixPath("/r") / n for n in expected])

    def test_a_mock_or_grader_naming_what_the_image_lacks_fails(self):
        self.fixture.generate()
        evals = plugin_check.EVALS_DIR.as_posix()
        self.fixture.write(f"{evals}/mocks/image/_server.md",
                           "---\ntype: agent\ntools: [save_method, list_klasses]\n---\n\n"
                           f"Answer.\n\n{plugin_check.SOURCES_BEGIN}\n{plugin_check.SOURCES_END}\n")
        self.fixture.write(f"{evals}/mocks/image/image_info.md",
                           "---\nexpect:\n  verbose: boolean\n---\n\n{}\n")
        self.fixture.write(f"{evals}/first-case/graders/saved.md",
                           f"---\ntype: tool_used\ntool: {PREFIX}save_method\n"
                           "input_match: '\"klass\"\\s*:\\s*\"Square\"|\"source\":'\n---\n")
        self.fixture.generate()
        out = self.assertFails("its tools: name 'list_klasses', which the image's table lacks")
        self.assertIn("expect: guards 'verbose', which image_info does not take", out)
        self.assertIn("input_match names the argument 'klass', which save_method does not take",
                      out)
        self.assertNotIn("'source', which", out)

    # --- The binary and the scaffold on Windows ----------------------------------------------

    def test_the_binary_resolves_with_windows_extensions(self):
        directory = self.tmp / "target" / "debug"
        directory.mkdir(parents=True)
        named = directory / "manytalk"
        self.assertIsNone(plugin_check.resolve_binary(named, windows=False))
        self.assertIsNone(plugin_check.resolve_binary(named, windows=True))
        exe = directory / "manytalk.exe"
        exe.write_bytes(b"MZ")
        with mock.patch.dict(os.environ, {"PATHEXT": ".COM;.EXE;.BAT;.CMD"}):
            self.assertEqual(plugin_check.resolve_binary(named, windows=True), exe)
            self.assertEqual(plugin_check.resolve_binary(exe, windows=True), exe)
        self.assertIsNone(plugin_check.resolve_binary(named, windows=False),
                          "POSIX takes the path as given")
        named.write_bytes(b"#!/bin/sh\n")
        self.assertEqual(plugin_check.resolve_binary(named, windows=False), named)

    def test_the_scaffolds_environment(self):
        home, temporary = self.tmp / "home", self.tmp / "t"
        shell = {"PATH": "/usr/bin", "SECRET": "x", "SystemRoot": "C:\\Windows",
                 "WINDIR": "C:\\Windows", "COMSPEC": "C:\\Windows\\system32\\cmd.exe",
                 "PATHEXT": ".EXE"}
        posix = plugin_check.scaffold_env(home, temporary, windows=False, environ=shell)
        self.assertEqual(posix, {"PATH": "/usr/bin", "HOME": str(home), "TERM": "dumb",
                                 "TMPDIR": str(temporary)})
        windows = plugin_check.scaffold_env(home, temporary, windows=True, environ=shell)
        self.assertEqual(windows["SYSTEMROOT"], "C:\\Windows")
        self.assertEqual(windows["COMSPEC"], "C:\\Windows\\system32\\cmd.exe")
        self.assertEqual((windows["USERPROFILE"], windows["TEMP"], windows["TMP"]),
                         (str(home), str(temporary), str(temporary)))
        self.assertNotIn("SECRET", windows)

    # --- claude plugin validate: the administrator's opt-in ------------------------------------

    @unittest.skipIf(WINDOWS, "the stand-in claude is a POSIX shell script")
    def test_validate_runs_only_under_the_opt_in(self):
        self.fixture.generate()
        bin_dir = self.tmp / "bin"
        bin_dir.mkdir()
        log = self.tmp / "claude.log"
        claude = bin_dir / "claude"
        claude.write_text(f'#!/bin/sh\necho "$*" >> {log}\nexit "${{CLAUDE_EXIT:-0}}"\n',
                          encoding="utf-8")
        claude.chmod(claude.stat().st_mode | stat.S_IXUSR)
        os.environ["PATH"] = f"{bin_dir}{os.pathsep}{os.environ['PATH']}"
        status, out = self.fixture.check()
        self.assertEqual(status, 0, out)
        self.assertIn("validate: skipped", out)
        self.assertFalse(log.exists(), "claude ran without the opt-in")
        os.environ["MT_PLUGIN_VALIDATE"] = "1"
        status, out = self.fixture.check()
        self.assertEqual(status, 0, out)
        lines = log.read_text(encoding="utf-8").splitlines()
        root = self.tmp.resolve()
        self.assertEqual(lines, [f"plugin validate --strict {root / 'claude-code'}",
                                 f"plugin validate --strict {root / 'claude-code/plugins/manytalk'}"])
        os.environ["CLAUDE_EXIT"] = "1"
        self.assertFails("claude plugin validate --strict claude-code: exit status 1")

    def test_validate_under_the_opt_in_without_claude_fails(self):
        self.fixture.generate()
        os.environ["MT_PLUGIN_VALIDATE"] = "1"
        with mock.patch.object(plugin_check.shutil, "which", return_value=None):
            self.assertFails("MT_PLUGIN_VALIDATE=1, and no claude on PATH")

    # --- The readers ---------------------------------------------------------------------------

    def test_the_front_matter_reader(self):
        front, body = plugin_check.parse_front_matter(textwrap.dedent('''
            ---
            name: workflow
            description: >-
              One line,
              and its continuation.
            allowed-tools:
              - a
              - b
            target:
              source: file
              path: 'src/x.st'
            pattern: '#''\\*Shapes'' \\}'
            tools: [one, two]
            max: 0
            ---
            Body.
        ''').lstrip("\n"))
        self.assertEqual(front["description"], "One line, and its continuation.")
        self.assertEqual(front["allowed-tools"], ["a", "b"])
        self.assertEqual(front["target"], {"source": "file", "path": "src/x.st"})
        self.assertEqual(front["pattern"], "#'\\*Shapes' \\}")
        self.assertEqual(front["tools"], ["one", "two"])
        self.assertEqual(front["max"], 0)
        self.assertEqual(body.strip(), "Body.")
        self.assertEqual(plugin_check.parse_front_matter("# No front matter\n")[0], None)

    def test_the_examples_reader(self):
        root = self.tmp
        self.fixture.write(f"{plugin_check.SKILLS_DIR.as_posix()}/testing/references/details.md",
                           "# D\n\n```smalltalk run\n| s |\ns := 'a'.\ns\n\"=> 'a'\"\n"
                           "\"=> ''quoted\"\" text\"\n```\n\n```smalltalk\nnot run\n```\n")
        examples = [e for e in plugin_check.examples_in(root) if "testing/references" in e.file]
        self.assertEqual(len(examples), 1)
        self.assertEqual(examples[0].source, "| s |\ns := 'a'.\ns")
        self.assertEqual(examples[0].expected, ["'a'", "''quoted\" text"])


if __name__ == "__main__":
    unittest.main()
