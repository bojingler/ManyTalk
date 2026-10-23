"""Tests for tools/docs_check.py (ADR-021 H, J.2; WS-D7.1): every relative link in the Markdown
files of a tree resolves — inline links, images, reference definitions, angle-bracket and quoted
forms, fragments and queries dropped —, URLs, bare fragments and links inside code are not links,
the skipped directories are skipped, the allow-list reports the owner's links as known failures
without failing, and the repository itself passes."""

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
        self.write("README.md", "See [history](docs/history.md) and [dev](docs/development.md).\n")
        self.write("docs/development.md", "# Dev\n")
        self.write("target/notes.md", "[broken](nowhere.md)\n")
        self.write("build/notes.md", "[broken](nowhere.md)\n")
        self.write(".claude/notes.md", "[broken](nowhere.md)\n")
        self.write("plans/notes.md", "[broken](nowhere.md)\n")
        self.write("spikes/x/target/notes.md", "[broken](nowhere.md)\n")
        self.write("spikes/x/README.md", "[ok](../../README.md)\n")
        report = self.check()
        self.assertEqual(report.files, 3)
        self.assertEqual([str(link) for link in report.unresolved], ["README.md -> docs/history.md"])
        allowed = self.check(("README.md", "docs/history.md"), ("docs/development.md", "missing.md"))
        self.assertTrue(allowed.ok)
        self.assertEqual([str(link) for link in allowed.allowed_unresolved], ["README.md -> docs/history.md"])
        self.assertEqual([str(link) for link in allowed.unused_allowed], ["docs/development.md -> missing.md"])
        self.assertEqual(allowed.allowed_resolved, [])
        # Once the owner adds the document, the entry is reported as one to remove.
        self.write("docs/history.md", "# History\n")
        resolved = self.check(("README.md", "docs/history.md"))
        self.assertTrue(resolved.ok)
        self.assertEqual([str(link) for link in resolved.allowed_resolved], ["README.md -> docs/history.md"])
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

    def test_the_allow_list_format(self):
        path = self.write("allow.txt", """
            # a comment

            README.md docs/history.md   # trailing comment
            """)
        self.assertEqual(docs_check.load_allow_list(path), [docs_check.Link("README.md", "docs/history.md")])
        self.assertEqual(docs_check.load_allow_list(None), [])
        self.assertEqual(docs_check.load_allow_list(self.root / "absent.txt"), [])


class DocsCheckRepositoryTests(unittest.TestCase):
    def test_the_repository_passes_with_its_allow_list(self):
        allow = REPO / "tools" / "docs_check_allow.txt"
        self.assertTrue(allow.exists())
        entries = docs_check.load_allow_list(allow)
        self.assertIn(docs_check.Link("README.md", "docs/history.md"), entries)
        report = docs_check.check(REPO, entries)
        self.assertTrue(report.ok, [str(link) for link in report.unresolved])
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
