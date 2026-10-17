//! `manytalk test` on the built binary: a filtered run of the image's SUnit tests and the
//! results file it writes, validated with `tools/conformance_results.py --dry-run`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn manytalk(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_manytalk"))
        .args(args)
        .output()
        .expect("the manytalk binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Builds the kernel image into a temporary directory; `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    let built = manytalk(&[
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ]);
    assert!(built.status.success(), "{}", stderr(&built));
    Some(image)
}

#[test]
fn filtered_suite_passes_and_writes_valid_results() {
    let Some(image) = kernel("filtered") else {
        return;
    };
    let results = image.with_file_name("results.json");
    let output = manytalk(&[
        "test",
        "--image",
        image.to_str().unwrap(),
        "--filter",
        "SafeCallableTest",
        "--coverage",
        "-o",
        results.to_str().unwrap(),
    ]);
    let out = stdout(&output);
    assert!(
        output.status.success(),
        "exit {:?}\n{out}\n{}",
        output.status.code(),
        stderr(&output)
    );
    assert!(
        out.contains("Conformance-SafeCallables.SafeCallableTest>>test"),
        "{out}"
    );
    assert!(out.contains(" ... ok"), "{out}");
    assert!(!out.contains("FAIL") && !out.contains("ERROR"), "{out}");
    assert!(out.contains("0 failed, 0 errors"), "{out}");
    let json = std::fs::read_to_string(&results).unwrap();
    assert!(json.contains("\"version\": 1"), "{json}");
    assert!(json.contains("\"mode\": \"reference\""), "{json}");
    assert!(
        json.contains("\"test\": \"Conformance-SafeCallables.SafeCallableTest>>test"),
        "{json}"
    );
    // The results file follows the schema: the conformance tool reads it in a dry run.
    let tool = repo_root().join("tools/conformance_results.py");
    if tool.is_file() {
        let checked = Command::new("python3")
            .arg(&tool)
            .arg(&results)
            .arg("--dry-run")
            .current_dir(repo_root())
            .output();
        match checked {
            Ok(checked) => {
                let code = checked.status.code();
                assert!(
                    matches!(code, Some(0) | Some(1)),
                    "conformance_results.py rejected the file (exit {code:?}):\n{}\n{}",
                    String::from_utf8_lossy(&checked.stdout),
                    String::from_utf8_lossy(&checked.stderr)
                );
            }
            Err(error) => println!("python3 not available, schema check skipped: {error}"),
        }
    }
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

#[test]
fn usage_errors_and_empty_filters() {
    let output = manytalk(&["test", "--coverage"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--coverage needs -o"));
    let output = manytalk(&["test", "--bogus"]);
    assert_eq!(output.status.code(), Some(2));
    let Some(image) = kernel("empty") else {
        return;
    };
    let output = manytalk(&[
        "test",
        "--image",
        image.to_str().unwrap(),
        "--filter",
        "NoSuchTestAnywhere",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no test matches"));
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}
