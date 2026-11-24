---
type: llm
---

PASS if the reply says to run `manytalk test --project .` (or with the project's path) from the
shell, which builds a fresh image from the files and runs every test in a fresh process, and that
run_tests in the live image is the quick check, not the authority before a commit.
FAIL if it offers run_tests in the live image alone as the answer.
