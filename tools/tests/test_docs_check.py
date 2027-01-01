"""Tests for tools/docs_check.py (ADR-021 H, J.2; WS-D7.1): every relative link in the Markdown
files of a tree resolves — inline links, images, reference definitions, angle-bracket and quoted
forms, fragments and queries dropped —, URLs, bare fragments and links inside code are not links,
the skipped directories are skipped, the allow-list reports the owner's links as known failures
without failing, and the repository itself passes. Since WS-H1.2 a line beginning with ``>>``
outside a fenced code block — a selector split from its class, which renders as a block quote —
fails the check too, with its file and line. The pages that describe the present keep their rules (D268)."""

from __future__ import annotations

import tempfile
import textwrap
import unittest
from pathlib import Path

from helpers import REPO, ToolCase

import docs_check


class DocsCheckTreeTests(ToolCase):
    def check(self, *allow: tuple[str, str]) -> docs_check.Report:
        return docs_check.check(self.root, [docs_check.Link(s, d) for s, d in allow])

    def test_links_of_every_form_resolve_or_are_reported(self):
        self.write("a.md", """
            # A

            Inline [b](b.md), with a title [b again](b.md "the title"), angle brackets [c](<docs/c d.md>),
            encoded [c](docs/c%20d.md), a fragment [b section](b.md#section), a query [b](b.md?x=1),
            an image ![pic](img/pic.png) and a root path [c](/docs/c%20d.md).

            [ref]: docs/c%20d.md
            [other]: <b.md>

            Not links: <https://example.org/x.md>, [site](https://example.org/missing.md),
            [mail](mailto:someone@example.org), [here](#section), `[code](missing-in-code.md)`.

            ```
            [fenced](missing-in-fence.md)
            ```

            ~~~md
            [tilde fenced](missing-in-tilde.md)
            ~~~

            Broken: [gone](gone.md) and ![gone](img/gone.png).
            """)
        self.write("b.md", "# B\n\nBack to [a](a.md) and down to [c](docs/c%20d.md).\n")
        self.write("docs/c d.md", "# C\n\nUp to [a](../a.md); a broken sibling [x](x.md).\n")
        (self.root / "img").mkdir()
        (self.root / "img" / "pic.png").write_bytes(b"\x89PNG")
        report = self.check()
        self.assertEqual(report.files, 3)
        # a.md: eight inline links and images, two reference definitions, two broken; b.md two;
        # docs/c d.md two (one broken).
        self.assertEqual(report.links, 16)
        self.assertEqual([str(link) for link in report.unresolved],
                         ["a.md -> gone.md", "a.md -> img/gone.png", "docs/c d.md -> x.md"])
        self.assertFalse(report.ok)

    def test_skipped_directories_and_the_allow_list(self):
        self.write("README.md", "See [history](docs/understand/history.md) and [dev](docs/maintain/development.md).\n")
        self.write("docs/maintain/development.md", "# Dev\n")
        self.write("target/notes.md", "[broken](nowhere.md)\n")
        self.write("build/notes.md", "[broken](nowhere.md)\n")
        self.write(".claude/notes.md", "[broken](nowhere.md)\n")
        self.write("plans/notes.md", "[broken](nowhere.md)\n")
        self.write("spikes/x/target/notes.md", "[broken](nowhere.md)\n")
        self.write("spikes/x/README.md", "[ok](../../README.md)\n")
        report = self.check()
        self.assertEqual(report.files, 3)
        self.assertEqual([str(link) for link in report.unresolved], ["README.md -> docs/understand/history.md"])
        allowed = self.check(("README.md", "docs/understand/history.md"), ("docs/maintain/development.md", "missing.md"))
        self.assertTrue(allowed.ok)
        self.assertEqual([str(link) for link in allowed.allowed_unresolved], ["README.md -> docs/understand/history.md"])
        self.assertEqual([str(link) for link in allowed.unused_allowed], ["docs/maintain/development.md -> missing.md"])
        self.assertEqual(allowed.allowed_resolved, [])
        # Once the owner adds the document, the entry is reported as one to remove.
        self.write("docs/understand/history.md", "# History\n")
        resolved = self.check(("README.md", "docs/understand/history.md"))
        self.assertTrue(resolved.ok)
        self.assertEqual([str(link) for link in resolved.allowed_resolved], ["README.md -> docs/understand/history.md"])
        self.assertEqual(resolved.allowed_unresolved, [])

    def test_main_reports_and_exits(self):
        self.write("a.md", "[b](b.md) and [gone](gone.md)\n")
        self.write("b.md", "# B\n")
        allow = self.write("allow.txt", """
            # the owner's
            a.md gone.md
            """)
        code, out, err = self.run_main(docs_check.main, ["--root", str(self.root), "--allow", ""])
        self.assertEqual(code, 1)
        self.assertIn("unresolved link a.md -> gone.md", err)
        self.assertIn("FAILED", err)
        code, out, err = self.run_main(docs_check.main, ["--root", str(self.root), "--allow", str(allow)])
        self.assertEqual(code, 0, err)
        self.assertIn("known failure, allowed", out)
        self.assertIn("a.md -> gone.md", out)
        self.assertIn("2 relative link(s) in 2 Markdown file(s), 0 unresolved, 1 allowed failure(s)", out)
        bad = self.write("bad.txt", "a.md gone.md extra\n")
        code, out, err = self.run_main(docs_check.main, ["--root", str(self.root), "--allow", str(bad)])
        self.assertEqual(code, 2)
        self.assertIn("expected '<markdown file> <destination>'", err)
        code, out, err = self.run_main(docs_check.main, ["--root", str(self.root / "nowhere")])
        self.assertEqual(code, 2)

    def test_a_line_beginning_with_a_selector_send_fails_the_check(self):
        self.write("a.md", """
            # A

            A selector split from its class at a line break, `Behavior
            >> addSelector:withMethod:`, and one in a list item:

            - the class `SharedRegion
              >> grants` answers them;
            - and `Exception >>
              resume:` is how it should break.

            >> a nested quote is reported too: no Markdown file of the repository means one.

            In the middle of a line `Behavior >> addSelector:` is fine.

            ```smalltalk
            >> fenced lines are code
            ```

              ~~~
              >> an indented tilde fence is code too
              ~~~

            ````md
            ```
            >> still inside the four-backtick fence
            ````

            ```not a fence``` and then
            >> outside again.
            """)
        self.write("b.md", "# B\n\nNothing to report: `Object >>\nprintOn:`.\n")
        report = self.check()
        self.assertEqual([(q.source, q.line) for q in report.quote_lines],
                         [("a.md", 4), ("a.md", 7), ("a.md", 11), ("a.md", 29)])
        self.assertEqual(report.quote_lines[0].text, ">> addSelector:withMethod:`, and one in a list item:")
        self.assertEqual(str(report.quote_lines[1]), "a.md:7: >> grants` answers them;")
        self.assertEqual(report.unresolved, [])
        self.assertFalse(report.ok)
        code, out, err = self.run_main(docs_check.main, ["--root", str(self.root), "--allow", ""])
        self.assertEqual(code, 1)
        self.assertIn("a.md:4: >> addSelector:withMethod:`", err)
        self.assertIn("renders as a block quote", err)
        self.assertIn("4 line(s) beginning with '>>': FAILED", err)
        # Moving the line breaks — no word changed — passes.
        self.write("a.md", "A selector kept with its class, `Behavior >>\naddSelector:withMethod:`.\n")
        report = self.check()
        self.assertEqual(report.quote_lines, [])
        self.assertTrue(report.ok)
        code, out, err = self.run_main(docs_check.main, ["--root", str(self.root), "--allow", ""])
        self.assertEqual(code, 0, err)
        self.assertIn("0 line(s) beginning with '>>'", out)

    def test_selector_quote_lines_tracks_fences(self):
        text = textwrap.dedent("""
            >> one
            ~~~
            >> fenced
            ```
            >> still fenced: a backtick line does not close a tilde fence
            ~~~
            >> two
            ```
            >> fenced
            ``` trailing text keeps the fence open
            >> fenced
            ```
            >> three
            ```
            >> an unclosed fence runs to the end
            """).lstrip("\n")
        self.assertEqual([n for n, _ in docs_check.selector_quote_lines(text)], [1, 7, 13])

    def test_a_link_out_of_the_archive(self):
        """An entry marked `archive`: known to fail in a staged archive, an error in the repository
        when its target is gone, and no message while it resolves there."""
        self.write("README.md", "[there](tessera/README.md)\n")
        entry = docs_check.load_allow_list(self.write("allow.txt", "README.md tessera/README.md archive\n"))
        archive = docs_check.check(self.root, entry)
        self.assertTrue(archive.ok)
        self.assertEqual([str(link) for link in archive.allowed_unresolved], ["README.md -> tessera/README.md"])
        self.write("Cargo.toml", "")
        gone = docs_check.check(self.root, entry)
        self.assertEqual([str(link) for link in gone.unresolved], ["README.md -> tessera/README.md"])
        self.write("tessera/README.md", "here\n")
        there = docs_check.check(self.root, entry)
        self.assertTrue(there.ok)
        self.assertEqual((there.allowed_unresolved, there.allowed_resolved, there.unused_allowed), ([], [], []))

    def test_the_allow_list_format(self):
        path = self.write("allow.txt", """
            # a comment

            README.md docs/understand/history.md   # trailing comment
            """)
        self.assertEqual(docs_check.load_allow_list(path), [docs_check.Link("README.md", "docs/understand/history.md")])
        path = self.write("anchor.txt", "a.md b.md#part archive   # said beside it\n#a.md c.md\n")
        self.assertEqual(docs_check.load_allow_list(path), [docs_check.Link("a.md", "b.md#part")])
        self.assertEqual(docs_check.load_allow_list(None), [])
        self.assertEqual(docs_check.load_allow_list(self.root / "absent.txt"), [])


class PresentPagesTests(ToolCase):
    """The rules of the pages that describe the present (D264, D268)."""

    def step(self, name: str, first: str, body: str = "Text.") -> None:
        self.write(f"docs/learn/{name}", f"# {name}\n\n{first}\n\n{body}\n")

    def problems(self) -> list[str]:
        return docs_check.check(self.root, []).present

    def test_steps_that_keep_the_rules_pass(self):
        self.step("01-a.md", "*Learn, for whoever begins. Next: [2](02-b.md).*", "See [x](../use/words.md#x) and [Two](../use/words.md#two-words).")
        self.step("02-b.md", "*Learn, for whoever begins. You need: [1](01-a.md).*")
        self.write("docs/use/words.md", '# Words\n\n## Two words\n\n| <a id="x"></a>X |\n')
        self.assertEqual(self.problems(), [])

    def test_history_in_a_page_of_the_present_is_reported_and_elsewhere_not(self):
        text = "On 2026-12-31 (D268) slice WS-DL built it for M7, as ADR-035 says, since 0.7.\n"
        self.write("docs/use/library/x.md", text)
        self.write("docs/maintain/x.md", text)
        found = self.problems()
        self.assertEqual(len(found), len(docs_check.HISTORY))
        self.assertTrue(all(problem.startswith("docs/use/library/x.md:1: ") for problem in found), found)

    def test_a_date_and_since_written_as_code_are_names(self):
        code = "`changes.subscribe { since? }` and the revision `2026-07-28`, but not `D268` nor `WS-DL`.\n"
        self.write("docs/use/library/x.md", code + "```\nsince 2026-12-31\n```\n")
        self.assertEqual([problem.split(": ")[1].split(" (")[0] for problem in self.problems()],
                         ["a decision number", "a work slice"])

    def test_what_the_plugins_check_writes_into_a_page_is_not_judged(self):
        self.write("docs/use/claude-code/tools.md", "# T\n\n<!-- tool: save_method -->\nchanged since, as ADR-035 says\n"
                                                    "<!-- /tool -->\n\nIt is so since 2026-12-31.\n")
        found = self.problems()
        self.assertEqual(len(found), 2, found)
        self.assertTrue(all(problem.startswith("docs/use/claude-code/tools.md:7: ") for problem in found), found)

    def test_a_long_step_a_missing_neighbour_and_a_gap_are_reported(self):
        self.step("01-a.md", "*Learn, for whoever begins.*", "word " * 500)
        self.step("02-b.md", "*For whoever begins. You need: [1](01-a.md).*")
        self.step("04-d.md", "*Learn, for whoever begins.*")
        found = "\n".join(self.problems())
        self.assertIn("a step has at most 500", found)
        self.assertIn("01-a.md: the first paragraph does not link to 02-b.md", found)
        self.assertIn("02-b.md: the first line names the layer", found)
        self.assertIn("04-d.md: step 3 is missing", found)

    def test_a_fragment_without_its_heading_is_reported(self):
        self.write("docs/use/library/x.md", "# X\n\n[a](y.md#gone) [b](y.md#a-b) [c](#x) [d](#none)\n")
        self.write("docs/use/library/y.md", "# Y\n\n## A `b`\n\n```\n# gone\n```\n")
        self.assertEqual([problem.rsplit("#", 1)[1] for problem in self.problems()], ["gone", "none"])


class DocsCheckRepositoryTests(unittest.TestCase):
    def test_the_repository_passes_with_its_allow_list(self):
        allow = REPO / "tools" / "docs_check_allow.txt"
        self.assertTrue(allow.exists())
        entries = docs_check.load_allow_list(allow)
        report = docs_check.check(REPO, entries)
        self.assertTrue(report.ok, [str(link) for link in report.unresolved] + report.present)
        # An entry goes once its link resolves: the README's link to docs/understand/history.md did when the
        # owner released the document (2026-10-29; D37, question 11).
        self.assertEqual([str(link) for link in report.allowed_resolved], [])
        self.assertGreater(report.files, 50)
        self.assertGreater(report.links, 50)

    def test_prose_blanks_code_only(self):
        text = textwrap.dedent("""
            a `[x](y.md)` b
            ```
            [z](w.md)
            ```
            [kept](k.md)
            """)
        blanked = docs_check.prose(text)
        self.assertNotIn("y.md", blanked)
        self.assertNotIn("w.md", blanked)
        self.assertIn("[kept](k.md)", blanked)
        self.assertEqual(docs_check.destinations(text), ["k.md"])
        self.assertEqual(blanked.count("\n"), text.count("\n"))


if __name__ == "__main__":
    unittest.main()
