"""Tests for tools/cli_doc_check.py (slice WS-D2; the administrator, 2026-11-19): the options of the
parser's match arms, the commands, the variables read through ``env::var``, ``env::var_os`` and
``option_env!`` (constants resolved) and the features are read from a tree's sources; a name the
page leaves out fails the check, and so does a name the page keeps after the sources dropped it;
test modules, fenced examples, refused prefixes and the allow-list are not names; and the
repository's own page passes."""

from __future__ import annotations

import contextlib
import io

from helpers import REPO, ToolCase

import cli_doc_check

CLI_RS = '''
pub const COMMANDS: &[&str] = &["build", "run", "pack"];

fn parse_runtime_flag(args: &[&String], i: &mut usize) -> Result<bool, String> {
    match args[*i].as_str() {
        "--seed" => {}
        "--level0" | "--level0=restricted" => {}
        flag if flag.starts_with("--level0=") => return Err(String::new()),
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn parse(args: &[String]) -> Result<(), String> {
    match command.as_str() {
        "help" => Ok(()),
        "build" if level0 => Err(String::new()),
        "build" => parse_build(&rest),
        other => Err(format!("unknown command `{other}`")),
    }
}

fn parse_build(args: &[&String]) {
    match args[i].as_str() {
        "-o" | "--output" => {}
        flag if is_help(flag) => {}
    }
}

#[cfg(test)]
mod tests {
    fn arms() {
        match x {
            "--only-in-a-test" => {}
        }
    }
}
'''

SESSION_RS = '''
pub const IMAGE_ENV: &str = "MANYTALK_IMAGE";
fn read() {
    let a = std::env::var_os(IMAGE_ENV);
    let b = std::env::var("MANYTALK_GC_THREADS");
    let c = std::env::var_os("SystemRoot");
}
'''

HEAP_RS = '''
pub const KNOB: &str = "MANYTALK_GC_NURSERY";
pub const REGION_WORDS: usize = region_words(option_env!("MANYTALK_REGION"));
fn read(name: &str) {
    let a = std::env::var_os(KNOB);
    let b = std::env::var("MT_COPY_COUNTS");
    let c = std::env::var(name);
}
'''

CARGO_TOML = '''
[package]
name = "manytalk"

[features]
gc-log = ["mt-heap/gc-log"]
placement = []
'''

PAGE = '''
# The `manytalk` command line

## 1. Synopsis and commands

| Command | What it does |
|---|---|
| `help` | help |
| `build` | builds |
| `run` | runs |
| `pack` | not yet |

## 2. The runtime options

`--seed N`, `--level0`, `--level0=restricted`; `--level0=wide` is refused, `--level-0` unknown.
`build`'s `-o <image>`, `--output <image>`.

```
manytalk run --not-a-name-in-a-fence
```

`MANYTALK_IMAGE`, `MANYTALK_GC_THREADS`, `SystemRoot`, `MANYTALK_GC_NURSERY`, `MANYTALK_REGION`.

## 5. Measuring and test builds

| Feature | What it adds |
|---|---|
| `gc-log` | records |
| `placement` | moves |
'''


class CliDocCheckTreeTests(ToolCase):
    def setUp(self) -> None:
        super().setUp()
        self.write("crates/manytalk/src/cli.rs", CLI_RS)
        self.write("crates/manytalk/src/session.rs", SESSION_RS)
        self.write("crates/mt-heap/src/nursery.rs", HEAP_RS)
        self.write("crates/manytalk/Cargo.toml", CARGO_TOML)
        self.write("docs/use/cli.md", PAGE)

    def edit_page(self, old: str, new: str) -> None:
        path = self.root / "docs" / "use" / "cli.md"
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text)
        path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")

    def test_the_sources_are_read(self):
        sources = cli_doc_check.read_sources(self.root)
        self.assertEqual(sources.options,
                         {"--seed", "--level0", "--level0=restricted", "-o", "--output"})
        self.assertEqual(sources.refused_prefixes, {"--level0="})
        self.assertEqual(sources.commands, {"build", "run", "pack", "help"})
        # MANYTALK_* anywhere, constants resolved; any name the binary's crate reads; not
        # another crate's MT_* knob or a parameter.
        self.assertEqual(sources.variables,
                         {"MANYTALK_IMAGE", "MANYTALK_GC_THREADS", "SystemRoot",
                          "MANYTALK_GC_NURSERY", "MANYTALK_REGION"})
        self.assertEqual(sources.features, {"gc-log", "placement"})

    def test_a_complete_page_passes(self):
        report = cli_doc_check.check(self.root)
        self.assertEqual((report.missing, report.stale), ([], []))
        self.assertTrue(report.ok)

    def test_a_name_the_page_leaves_out_fails(self):
        self.edit_page("`--seed N`, ", "")
        self.edit_page(", `MANYTALK_REGION`", "")
        self.edit_page("| `placement` | moves |\n", "")
        self.edit_page("| `pack` | not yet |\n", "")
        report = cli_doc_check.check(self.root)
        self.assertEqual(report.missing, ["option --seed", "command pack",
                                          "variable MANYTALK_REGION", "feature placement"])
        self.assertFalse(report.ok)

    def test_a_name_the_sources_dropped_fails(self):
        self.edit_page("`--seed N`", "`--seed N`, `--seeds A..B`, `manytalk run --gone 1`")
        self.edit_page("`SystemRoot`", "`SystemRoot`, MANYTALK_GONE in prose")
        self.edit_page("| `pack` | not yet |", "| `pack` | not yet |\n| `serve` | gone |")
        self.edit_page("| `placement` | moves |", "| `placement` | moves |\n| `gc-gone` | x |")
        report = cli_doc_check.check(self.root)
        self.assertEqual(report.missing, [])
        self.assertEqual(report.stale, ["command serve", "feature gc-gone", "option --gone",
                                        "option --seeds", "variable MANYTALK_GONE"])

    def test_spans_that_name_no_option_are_not_read_for_options(self):
        # A cargo command's flags, a fence's example and a prose mention are not manytalk options.
        self.edit_page("## 5.", "`cargo build --release -p manytalk`, --prose-only.\n\n## 5.")
        self.assertTrue(cli_doc_check.check(self.root).ok)

    def test_the_main_entry_reports_and_exits(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(cli_doc_check.main(["--root", str(self.root)]), 0)
        self.assertIn("4 commands, 5 options, 5 variables, 2 features; 0 missing, 0 stale",
                      out.getvalue())
        self.edit_page("`--seed N`, ", "")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(cli_doc_check.main(["--root", str(self.root)]), 1)
        self.assertIn("docs/use/cli.md does not name the option --seed", out.getvalue())
        (self.root / "docs" / "use" / "cli.md").unlink()
        err = io.StringIO()
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(cli_doc_check.main(["--root", str(self.root)]), 2)
        self.assertIn("is missing", err.getvalue())


class CliDocCheckRepositoryTests(ToolCase):
    def test_the_repository_page_is_complete_and_current(self):
        report = cli_doc_check.check(REPO)
        self.assertEqual((report.missing, report.stale), ([], []))
        # The parser's commands and the shipped runtime options are all read.
        self.assertGreaterEqual(report.sources.commands,
                                {"help", "version", "build", "inspect", "verify", "run", "test",
                                 "serve", "convert", "lint", "pack"})
        self.assertGreaterEqual(report.sources.options,
                                {"--heap-limit", "--gc-threads", "--gc-compact", "--level0=broad",
                                 "--zeroed-semispaces", "-V", "-h"})
        self.assertGreaterEqual(report.sources.variables,
                                {"MANYTALK_IMAGE", "MANYTALK_GC_THREADS", "MANYTALK_GC_PLACEMENT",
                                 "MANYTALK_GC_COMPACT", "MANYTALK_COMPACT_REGION_WORDS"})
        # The allow-list stays short: each entry is a refused spelling the page names on purpose.
        self.assertLessEqual(len(cli_doc_check.ALLOWED_UNKNOWN), 3)


if __name__ == "__main__":
    import unittest
    unittest.main()
