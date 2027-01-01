"""Tests for tools/page_examples.py (D264, D268): the forms of a page for readers — an example with its
result, an error in the workspace's words, a time, a class with its methods, a project, commands with what
they print, a solution folded away —, each failure the check must report, and the order in which a reader has
the classes. The binary is a stand-in, a Python script that answers from a table; the repository's own
pages are read, and run by ``scripts/check.sh`` against the build."""

from __future__ import annotations

import contextlib
import io
import json
import os
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from helpers import REPO, ToolCase

import page_examples

# The stand-in: `run --eval` answers from the table PAGE_EXAMPLES_STUB names; `build --project` and
# `test --project` note the project's files beside it.
STUB = textwrap.dedent('''
    import json, os, sys
    from pathlib import Path
    table = Path(os.environ["PAGE_EXAMPLES_STUB"])
    args = sys.argv[1:]
    if args[0] == "run":
        status, out, err = json.loads(table.read_text(encoding="utf-8")).get(
            args[args.index("--eval") + 1], [1, "", "Unhandled Error"])
        print(out, end=""); print(err, end="", file=sys.stderr)
        sys.exit(status)
    if args[0] == "new":
        print("Made " + args[1] + "\\n" + sys.argv[0] + " test --project " + args[1])
        sys.exit(0)
    if args[0] in ("build", "test") and "--project" in args:
        project = Path(args[args.index("--project") + 1])
        broken = [p for p in project.rglob("*.st") if "BROKEN" in p.read_text(encoding="utf-8")]
        if broken:
            print(f"manytalk build: {broken[0]}:1: does not compile", file=sys.stderr)
            print("1 error", file=sys.stderr)
            sys.exit(1)
        with open(table.with_name("seen.txt"), "a", encoding="utf-8") as seen:
            seen.write(args[0] + " " + project.name + " " + str(sorted(
                p.relative_to(project).as_posix() for p in project.rglob("*.st"))) + "\\n")
        if args[0] == "test":
            print("built it", file=sys.stderr)
            print("1 tests: 1 passed (0.1 s)")
        sys.exit(0)
    Path(args[args.index("-o") + 1]).write_text("image", encoding="utf-8")
''').lstrip("\n")

ACCOUNT = """
```smalltalk
Class {
	#name : #Account,
	#superclass : #IdentityObject,
	#category : 'Bank'
}
```

```smalltalk method Account
deposit: anAmount
	balance := anAmount
```
"""


class PageExamplesTests(ToolCase):
    def setUp(self) -> None:
        super().setUp()
        self.stub = self.root / "stub.py"
        self.stub.write_text(STUB, encoding="utf-8")
        self.table = self.root / "table.json"
        (self.root / "corpus").mkdir()

    def page(self, name: str, text: str) -> None:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def run_tool(self, evals: dict[str, list]) -> tuple[int, str]:
        self.table.write_text(json.dumps(evals), encoding="utf-8")
        out = io.StringIO()
        with mock.patch.dict(os.environ, {"PAGE_EXAMPLES_STUB": str(self.table)}), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            status = page_examples.main(["--root", str(self.root), "--manytalk", str(self.stub)])
        return status, out.getvalue()

    def seen(self) -> str:
        path = self.root / "seen.txt"
        return path.read_text(encoding="utf-8") if path.exists() else ""

    def test_a_result_and_the_beginning_of_a_long_one(self):
        self.page("docs/learn/01-a.md", '```smalltalk\n3 + 4\n"=> 7"\n```\n\n```smalltalk\nbig\n"=> 123 …"\n```\n')
        self.assertEqual(self.run_tool({"3 + 4": [0, "7\n", ""], "big": [0, "123 456\n", ""]})[0], 0)
        status, out = self.run_tool({"3 + 4": [0, "8\n", ""], "big": [0, "123 456\n", ""]})
        self.assertEqual(status, 1)
        self.assertIn("docs/learn/01-a.md:1: printed ['8'], the example shows ['7']", out)

    def test_an_error_in_the_words_of_the_workspace(self):
        self.page("docs/learn/01-a.md", "```smalltalk\n'a' foo\n\"=> Message not understood: foo\"\n```\n")
        wrapped = page_examples.as_error(page_examples.read_pages(self.root).shown[0].example)
        self.assertIn("Compiler evaluate: '''a'' foo'", wrapped.source)
        words = [0, "'error: Message not understood: foo'\n", ""]
        self.assertEqual(self.run_tool({wrapped.source: words})[0], 0)
        # An answer that only reads like the text is no error.
        self.assertEqual(self.run_tool({wrapped.source: [0, "'Message not understood: foo'\n", ""]})[0], 1)

    def test_an_example_without_a_result_and_an_unknown_form_are_failures(self):
        self.page("docs/learn/01-a.md", "```smalltalk\n3 + 4\n```\n\n```smalltalk perhaps\n3\n```\n")
        status, out = self.run_tool({})
        self.assertEqual(status, 1)
        self.assertIn("01-a.md:1: an example that shows no result", out)
        self.assertIn("01-a.md:5: `smalltalk perhaps` is no form", out)

    def test_a_solution_folded_away_runs_too(self):
        self.page("docs/learn/01-a.md", "<details><summary>One way</summary>\n\n```smalltalk\nx\n\"=> 3\"\n```\n\n</details>\n")
        self.assertEqual(self.run_tool({"x": [0, "3\n", ""]})[0], 0)
        self.assertEqual(self.run_tool({"x": [0, "4\n", ""]})[0], 1)

    def test_a_time_differs_from_run_to_run_and_the_form_does_not(self):
        self.page("docs/learn/01-a.md", '```smalltalk\nx\n"=> #(500 70), for example"\n```\n')
        self.assertEqual(self.run_tool({"x": [0, "#(1234 5)\n", ""]})[0], 0)
        self.assertEqual(self.run_tool({"x": [0, "#(1234 nil)\n", ""]})[0], 1)
        self.assertEqual(self.run_tool({"x": [0, "#(1 2 3)\n", ""]})[0], 1)

    def test_classes_stay_for_the_later_steps_and_not_for_the_references(self):
        self.page("docs/learn/01-a.md", '```smalltalk\nx\n"=> 1"\n```\n' + ACCOUNT)
        self.page("docs/learn/02-b.md", '```smalltalk\nx\n"=> 1"\n```\n')
        self.page("docs/use/library/c.md", '```smalltalk\nx\n"=> 1"\n```\n')
        pages = page_examples.read_pages(self.root)
        self.assertEqual([len(shown.project.classes) for shown in pages.shown], [0, 1, 0])
        self.assertEqual(self.run_tool({"x": [0, "1\n", ""]})[0], 0)
        self.assertIn("build learn ['project.st', 'src/Bank/Account.class.st', 'src/Bank/package.st']", self.seen())
        text = (pages.last.write(self.root / "w") / "src/Bank/Account.class.st").read_text(encoding="utf-8")
        self.assertIn("Account >> deposit: anAmount [\n\tbalance := anAmount\n]", text)

    def test_a_method_shown_again_replaces_the_former_one(self):
        again = "```smalltalk method Account\ndeposit: aNumber\n\tbalance := 0\n```\n"
        self.page("docs/learn/01-a.md", ACCOUNT + again)
        self.assertEqual([source for _, source in page_examples.read_pages(self.root).last.methods],
                         ["deposit: aNumber\n\tbalance := 0"])

    def test_a_class_that_does_not_build_and_a_method_of_no_class_are_failures(self):
        self.page("docs/learn/01-a.md", ACCOUNT.replace("anAmount", "BROKEN"))
        self.assertIn("as the last step leaves them", self.run_tool({})[1])
        self.page("docs/learn/01-a.md", "```smalltalk method Account\nx\n\t^ 1\n```\n")
        self.assertIn("a method of Account, which no page has shown yet", self.run_tool({})[1])

    def test_a_refused_class_or_method_is_saved_and_not_kept(self):
        header = ACCOUNT.split("```")[1].removeprefix("smalltalk\n")
        method = "```smalltalk method Account class\nnew\n\t^ 'x'\n\"=> 2:2: no …\"\n```\n"
        again = f'```smalltalk\n{header.rstrip()}\n"=> nothing new"\n```\n'
        self.page("docs/learn/01-a.md", ACCOUNT + method + again + again.replace("Account", "Till"))
        pages = page_examples.read_pages(self.root)
        self.assertEqual(pages.problems, [])
        self.assertEqual([len(shown.project.methods) for shown in pages.shown], [1, 1, 1])
        self.assertEqual([name for name, _ in pages.last.classes], ["Account"])
        sources = [shown.example.source for shown in pages.shown]
        self.assertIn("MethodSave behavior: Account class source: 'new\n\t^ ''x''' category:", sources[0])
        self.assertIn("ClassUpdate className: #Account definition:", sources[1])
        self.assertIn("ClassSave package: #'Bank' definition:", sources[2])
        texts = ("2:2: no way", "nothing new", "nothing new")
        answers = {source: [0, f"'refused: {text}'\n", ""] for source, text in zip(sources, texts)}
        self.assertEqual(self.run_tool(answers)[0], 0)
        # Saved after all, and refused in other words.
        self.assertEqual(self.run_tool(answers | {sources[0]: [0, "'CodeChangeResult(#methodAdded)'\n", ""]})[0], 1)
        self.assertEqual(self.run_tool(answers | {sources[1]: [0, "'refused: something else'\n", ""]})[0], 1)

    def test_a_file_of_the_project_shown_whole(self):
        package = "```smalltalk src/Bank/package.st\nPackage { #name : #Bank, #temporaries : #classic }\n```\n"
        other = "```smalltalk src/Till/Integer.extension.st\nExtension { #name : #Integer }\n```\n"
        self.page("docs/learn/01-a.md", ACCOUNT + package + other + '```smalltalk\nx\n"=> 1"\n```\n')
        self.assertEqual(self.run_tool({"x": [0, "1\n", ""]})[0], 0)
        written = page_examples.read_pages(self.root).last.write(self.root / "w") / "src"
        self.assertIn("#classic", (written / "Bank" / "package.st").read_text(encoding="utf-8"))
        self.assertIn("#requires : [ #'Kernel-Objects', #'SUnit', #'Bank' ]",
                      (written / "Till" / "package.st").read_text(encoding="utf-8"))
        self.assertTrue((written / "Till" / "Integer.extension.st").is_file())

    def test_a_file_with_which_the_build_is_refused(self):
        text = '```smalltalk src/Bank/package.st\nBROKEN\n"=> src/Bank/package.st:1: does …"\n```\n'
        self.page("docs/learn/01-a.md", ACCOUNT + text)
        status, out = self.run_tool({})
        self.assertEqual(status, 0, out)
        self.assertEqual(page_examples.read_pages(self.root).last.files, ())
        self.page("docs/learn/01-a.md", ACCOUNT + text.replace("does", "has"))
        self.assertIn("said ['src/Bank/package.st:1: does not compile']", self.run_tool({})[1])
        self.page("docs/learn/01-a.md", ACCOUNT + text.replace("BROKEN", "Package { #name : #Bank }"))
        self.assertIn("`manytalk build` ended with 0", self.run_tool({})[1])

    def test_commands_with_what_they_print(self):
        project = "```smalltalk\nProject {\n\t#name : 'Bank',\n\t#sources : 'src'\n}\n```\n"
        test = ACCOUNT.replace("Account", "AccountTest").replace("IdentityObject", "TestCase")
        command = "```console\n$ ./manytalk test --project ../bank\nbuilt it\n1 tests: 1 passed …\n```\n"
        self.page("docs/learn/01-a.md", project + test + command + "```sh\n./manytalk serve\n```\n")
        status, out = self.run_tool({})
        self.assertEqual(status, 0, out)
        self.assertIn("1 blocks of commands not run", out)
        self.assertEqual(self.seen().count("test bank"), 2, "the page's command, and the tests at the end")
        self.page("docs/learn/01-a.md", project + test + command.replace("1 passed", "2 passed"))
        self.assertEqual(self.run_tool({})[0], 1)
        self.page("docs/learn/01-a.md", "```console\n$ rm -r x\n```\n")
        self.assertIn("only `./manytalk …` runs", self.run_tool({})[1])

    def test_a_path_of_windows_is_shown_as_on_the_other_systems(self):
        printed = "C:\\x\\manytalk.exe run: built ../bank\\build\\Bank.mtimage from the kernel's\r\nThere are 30 left.\n"
        lines = ["./manytalk run: built ../bank/build/Bank.mtimage from the kernel's", "There are 30 left."]
        self.assertEqual(page_examples.as_a_page_shows(printed, "C:\\x\\manytalk.exe", True), lines)
        self.assertEqual(page_examples.as_a_page_shows("a\\b\n", "/x/manytalk", False), ["a\\b"])

    def test_the_command_that_makes_the_project_names_it_from_there_on(self):
        command = "```console\n$ ./manytalk new ../my-shop\nMade ../my-shop\n./manytalk test --project ../my-shop\n```\n"
        self.page("docs/learn/01-a.md", ACCOUNT + command + '```smalltalk\nx\n"=> 1"\n```\n')
        status, out = self.run_tool({"x": [0, "1\n", ""]})
        self.assertEqual(status, 0, out)
        self.assertEqual([shown.project.name for shown in page_examples.read_pages(self.root).shown],
                         ["Learn", "My-shop"])
        self.assertIn("build my-shop ", self.seen())

    def test_a_line_of_the_projects_file_takes_the_place_of_the_old_one(self):
        new = "```console\n$ ./manytalk new ../bank\nMade ../bank\n```\n"
        line = "```smalltalk project.st\n#run : 'Account demo'\n```\n"
        run = "```console\n$ ./manytalk run --project ../bank\nbuilt it\n```\n"
        self.page("docs/learn/01-a.md", ACCOUNT + new + line + run)
        pages = page_examples.read_pages(self.root)
        self.assertEqual(pages.problems, [])
        self.assertEqual(pages.last.declaration,
                         "Project {\n\t#name : 'Bank',\n\t#sources : 'src',\n\t#run : 'Account demo'\n}")
        # One in the middle keeps its comma, and a key that the file has not is a fault of the page.
        self.page("docs/learn/01-a.md", ACCOUNT + new + line.replace("#run : 'Account demo'", "#sources : 'st'"))
        self.assertIn("\t#sources : 'st',\n", page_examples.read_pages(self.root).last.declaration)
        self.page("docs/learn/01-a.md", ACCOUNT + new + line.replace("#run", "#rum"))
        self.assertIn("project.st has no line #rum to change", page_examples.read_pages(self.root).problems[0])

    def test_no_page_and_no_binary(self):
        self.assertIn("no page at docs/learn", self.run_tool({})[1])
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(page_examples.main(["--root", str(self.root), "--manytalk", "gone"]), 2)


class RepositoryPagesTests(unittest.TestCase):
    def test_every_step_shows_something_that_runs(self):
        pages = page_examples.read_pages(REPO)
        self.assertEqual(pages.problems, [])
        shown = {Path(each.example.file).name for each in pages.shown}
        steps = {path.name for path in (REPO / "docs" / "learn").glob("[0-9][0-9]-*.md")}
        # The last step is a conversation with Claude Code, which no check starts.
        self.assertEqual({name[3:] for name in steps - shown}, {"working-with-claude-code.md"})


if __name__ == "__main__":
    unittest.main()
