"""Tests for tools/kept_values_check.py: what it finds in a tree of sources, and what it says of the table."""

import tempfile
import unittest
from pathlib import Path

import helpers  # noqa: F401  (tools/ on the path)

import kept_values_check as check

SOURCE = """\
use mt_core::layout::well_known_classes;
// well_known_classes::STRING in a comment is no question
pub(crate) fn keeps(interp: &Interpreter, oop: Oop) -> bool {
    let is = |oop| interp.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL);
    is(oop) // and w::BYTE_ARRAY here is none either
}
    pub fn reads<M: Mode>(oop: Oop) {
        if is_symbol(interp, heap, oop) || is_well_known(interp, heap, oop, w::STRING) {}
    }
fn is_symbol(interp: &Interpreter) {}
fn asks_nothing() { well_known_classes::ARRAY; }

#[cfg(test)]
mod tests {
    fn a_test() { well_known_classes::SYMBOL; }
}
"""
NAME = "crates/one/src/lib.rs"


class Found(unittest.TestCase):
    def test_the_functions_that_ask(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "crates/one/src").mkdir(parents=True)
            (root / NAME).write_text(SOURCE, encoding="utf-8")
            (root / "crates/one/src/more_tests.rs").write_text(SOURCE, encoding="utf-8")
            self.assertEqual(
                check.found(root),
                {(NAME, "keeps"): {"SYMBOL"}, (NAME, "reads"): {"STRING", "SYMBOL"}},
            )


class Compared(unittest.TestCase):
    def test_a_table_that_agrees(self):
        entries, wrong = check.table(f"# a comment\n\n{NAME} | keeps | SYMBOL, STRING | read | because\n")
        self.assertEqual(wrong, [])
        self.assertEqual(check.compare({(NAME, "keeps"): {"SYMBOL", "STRING"}}, entries), [])

    def test_what_is_not_listed_or_no_longer_there(self):
        entries, _ = check.table(f"{NAME} | keeps | SYMBOL | read | because\n{NAME} | gone | SYMBOL | read | because")
        wrong = check.compare({(NAME, "keeps"): {"SYMBOL", "STRING"}, (NAME, "new"): {"SYMBOL"}}, entries)
        self.assertEqual(len(wrong), 3, wrong)
        self.assertIn("gone of", wrong[0])
        self.assertIn("keeps asks for STRING", wrong[1])
        self.assertIn("new asks for SYMBOL", wrong[2])

    def test_a_line_that_says_nothing(self):
        text = f"{NAME} | keeps | SYMBOL | kept | because\n{NAME} | keeps | SYMBOL | read |\n{NAME} | keeps | SYMBOL | read | twice"
        _, wrong = check.table(text)
        self.assertEqual(len(wrong), 3, wrong)
        self.assertIn("'kept' is none of", wrong[0])
        self.assertIn("five parts", wrong[1])
        self.assertIn("a line already", wrong[2])


class TheRepository(unittest.TestCase):
    def test_the_table_is_the_codes(self):
        self.assertEqual(check.main([]), 0)


if __name__ == "__main__":
    unittest.main()
