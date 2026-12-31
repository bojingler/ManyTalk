"""Tests of tessera/tools/plugin_check.py: the copies' rendering, the names and the examples it
reads, and the repository's own plugin passing the static checks."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import plugin_check as check  # noqa: E402  (tessera's, loaded from tessera/tools)


def write(root: Path, rel: str, text: str) -> Path:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


class RenderCopyTest(unittest.TestCase):
    def render(self, text: str) -> str:
        rendered = check.render_copy(text, "page.md")
        header = check.COPY_HEADER.format(page="tessera/docs/page.md")
        self.assertTrue(rendered.startswith(header))
        return rendered[len(header):]

    def test_a_link_named_by_its_file_becomes_its_path(self):
        self.assertEqual(self.render("see [guide.md](guide.md)."), "see `tessera/docs/guide.md`.")

    def test_a_link_whose_text_is_part_of_the_file_name_becomes_its_path(self):
        page = "ADR-T01-tessera-remote-objects.md"
        self.assertEqual(self.render(f"([ADR-T01](../../docs/maintain/adr/{page}))"),
                         f"(`docs/maintain/adr/{page}`)")

    def test_another_text_is_kept_beside_the_path(self):
        self.assertEqual(self.render("the [record](checker.md#format)"),
                         "the record (`tessera/docs/checker.md`)")

    def test_a_link_within_the_page_and_an_address_stay_readable(self):
        self.assertEqual(self.render("[below](#limits), [site](https://example.org/x)"),
                         "below, [site](https://example.org/x)")


class NamesTest(unittest.TestCase):
    def test_a_class_the_project_lacks_and_an_unknown_skill_are_reported(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            write(root, "tessera/src/Tessera-Homes/TesseraHome.class.st",
                  "Class {\n\t#name : #TesseraHome,\n\t#superclass : #Actor\n}\n")
            write(root, f"{check.SKILLS_DIR.as_posix()}/requests/SKILL.md",
                  "A `TesseraHome` and a `TesseraNoSuchClass`; see tessera:requests and "
                  "tessera:nothing, and manytalk:workflow.\n")
            problems, _ = check.check_names(root)
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("TesseraNoSuchClass is no class of the project", problems[0])
        self.assertIn("tessera:nothing names no skill of tessera", problems[1])


class ExamplesTest(unittest.TestCase):
    def test_marked_blocks_are_read_with_their_expected_lines(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            write(root, f"{check.SKILLS_DIR.as_posix()}/testing/SKILL.md",
                  "```smalltalk run\n3 + 4\n\"=> 7\"\n```\n\n"
                  "```smalltalk\nnot run\n```\n\n"
                  "```tonel\nClass { #name : #Shop }\n```\n")
            examples = check.examples_in(root)
        self.assertEqual([(e.kind, e.source, e.expected) for e in examples],
                         [("run", "3 + 4", ["7"]), ("tonel", "Class { #name : #Shop }", [])])


class RepositoryTest(unittest.TestCase):
    def test_the_plugin_passes_the_static_checks(self):
        root = check.ROOT
        for name, (problems, _) in (("manifests", check.check_manifests(root)),
                                    ("layout", check.check_layout(root)),
                                    ("skills", check.check_skills(root)),
                                    ("copies", check.check_copies(root, False)),
                                    ("names", check.check_names(root)),
                                    ("evals", check.check_evals(root))):
            self.assertEqual(problems, [], name)


if __name__ == "__main__":
    unittest.main()
