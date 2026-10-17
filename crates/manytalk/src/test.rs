//! `manytalk test`: run the image's SUnit tests, one fresh process per test method, and
//! optionally write the version-1 results file of `docs/conformance.md`.
//!
//! Test classes are the class objects of the `CLASS_TABLE` whose superclass chain contains
//! `TestCase` (not `TestCase` itself); their test selectors are the unary `test*` selectors of
//! every class in the chain except `TestCase` (as `TestCase class >> testSelectors` does). A
//! test runs as `(Class selector: #sel) runCase` in a process of its own against the post-boot
//! image (no initialisation here, ADR-009). Outcomes: `Done` → passed; an unhandled `TestFailure` → failed with the
//! exception's `messageText`; any other unhandled exception, a fatal interpreter error or an
//! exhausted step budget → error with the host's report. Tests are named
//! `Package.Class>>selector`, the package from the class object's `PACKAGE` slot.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use mt_boot::{ImageView, class_index_of};
use mt_core::ClassIndex;
use mt_core::layout::class_object;
use mt_interp::Step;
use mt_process::Termination;

use crate::session::{Outcome, Session, ensure_image};

/// Arguments of `manytalk test`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestArgs {
    /// `--image PATH`.
    pub image: Option<PathBuf>,
    /// `--filter SUBSTRING`: run only tests whose `Package.Class>>selector` contains it.
    pub filter: Option<String>,
    /// `--coverage`: write the results file.
    pub coverage: bool,
    /// `-o FILE`: where the results go.
    pub output: Option<PathBuf>,
}

/// One test method of the image. The class is kept as its class-table index, never as an
/// oop: objects move at every collection, and the class record is updated by the collector.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TestMethod {
    class: ClassIndex,
    name: String,
    selector: String,
}

/// The status of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Passed,
    Failed,
    Error,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Passed => "passed",
            Status::Failed => "failed",
            Status::Error => "error",
        }
    }
}

/// Every test method of the image, sorted by name.
fn test_methods(session: &Session) -> Vec<TestMethod> {
    let Ok(view) = ImageView::new(&session.heap) else {
        return Vec::new();
    };
    let nil = view.nil();
    let mut methods = Vec::new();
    for class in view.class_table() {
        if view.slot(class, class_object::THIS_CLASS) != Some(nil) {
            continue;
        }
        let chain = view.superclass_chain(class);
        let names: Vec<String> = chain
            .iter()
            .map(|c| view.class_name(*c).unwrap_or_default())
            .collect();
        let Some(test_case) = names.iter().position(|n| n == "TestCase") else {
            continue;
        };
        let class_name = names.last().cloned().unwrap_or_default();
        if class_name == "TestCase" {
            continue;
        }
        let package = view
            .slot(class, class_object::PACKAGE)
            .and_then(|p| view.text(p))
            .unwrap_or_default();
        let mut selectors = BTreeSet::new();
        for (c, name) in chain.iter().zip(&names) {
            if name == "TestCase" || chain.iter().position(|x| x == c) < Some(test_case) {
                continue;
            }
            for selector in view.selectors(*c) {
                if selector.starts_with("test") && !selector.contains(':') {
                    selectors.insert(selector);
                }
            }
        }
        let Some(index) = class_index_of(&view, class) else {
            continue;
        };
        for selector in selectors {
            methods.push(TestMethod {
                class: index,
                name: format!("{package}.{class_name}>>{selector}"),
                selector,
            });
        }
    }
    methods.sort_by(|a, b| a.name.cmp(&b.name));
    methods
}

/// Runs one test in a fresh process.
fn run_test(session: &mut Session, test: &TestMethod) -> (Status, String) {
    let Some(selector_selector) = session.symbol("selector:") else {
        return (Status::Error, "the image has no #selector:".to_string());
    };
    let Some(selector) = session.symbol(&test.selector) else {
        return (Status::Error, "the selector is not interned".to_string());
    };
    let Some(class) = session
        .heap
        .classes()
        .get(test.class)
        .map(|record| record.class_object)
        .filter(|class| class.is_reference())
    else {
        return (
            Status::Error,
            "the test class has no class object".to_string(),
        );
    };
    session.reports.quiet.set(true);
    *session.reports.last.borrow_mut() = None;
    let mut process =
        match session
            .interp
            .spawn_send(&mut session.heap, class, selector_selector, &[selector])
        {
            Ok(process) => process,
            Err(error) => return (Status::Error, format!("cannot start: {error}")),
        };
    let case = match session.run_bounded(&mut process) {
        Outcome::Step(Step::Done(case)) => case,
        other => return (Status::Error, format!("selector: ended with {other:?}")),
    };
    let outcome = session.send(&mut process, case, "runCase", &[]);
    session.reports.quiet.set(false);
    match outcome {
        Ok(Outcome::Step(Step::Done(_))) => (Status::Passed, String::new()),
        Ok(Outcome::Step(Step::Terminated(Termination::Unhandled(exception)))) => {
            if session.is_kind_of(exception, "TestFailure") {
                let message = session
                    .message_text(exception)
                    .unwrap_or_else(|| "test failure".to_string());
                (Status::Failed, message)
            } else {
                let report = session.reports.last.borrow().clone().unwrap_or_else(|| {
                    session
                        .interp
                        .describe_exception(&session.heap, &process, exception)
                });
                (Status::Error, report)
            }
        }
        Ok(Outcome::Step(Step::Terminated(Termination::Cancelled))) => {
            (Status::Error, "the process was cancelled".to_string())
        }
        Ok(Outcome::Step(Step::Error(error))) => {
            (Status::Error, format!("fatal interpreter error: {error}"))
        }
        Ok(Outcome::Looped) => (Status::Error, "step budget exhausted".to_string()),
        Ok(Outcome::Step(Step::Continue | Step::Yield)) => {
            unreachable!("run_bounded steps through these")
        }
        Err(error) => (Status::Error, format!("cannot send runCase: {error}")),
    }
}

/// `seconds` since the Unix epoch as `YYYY-MM-DDThh:mm:ssZ`.
pub fn iso8601(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// A JSON string literal.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The version-1 results document of `docs/conformance.md`.
fn results_json(
    image: &str,
    started: &str,
    duration_ms: u128,
    results: &[(String, Status, String)],
) -> String {
    let mut out = String::new();
    out.push_str("{\n  \"version\": 1,\n  \"run\": {\n");
    out.push_str("    \"tool\": \"manytalk test --coverage\",\n");
    out.push_str(&format!(
        "    \"manytalk\": {},\n",
        json_string(env!("CARGO_PKG_VERSION"))
    ));
    out.push_str(&format!("    \"image\": {},\n", json_string(image)));
    out.push_str("    \"mode\": \"reference\",\n");
    out.push_str("    \"seed\": 1,\n");
    out.push_str(&format!("    \"started\": {},\n", json_string(started)));
    out.push_str(&format!("    \"duration_ms\": {duration_ms}\n"));
    out.push_str("  },\n  \"results\": [\n");
    for (i, (name, status, message)) in results.iter().enumerate() {
        out.push_str("    {\"test\": ");
        out.push_str(&json_string(name));
        out.push_str(", \"status\": ");
        out.push_str(&json_string(status.label()));
        if *status != Status::Passed {
            out.push_str(", \"message\": ");
            out.push_str(&json_string(message));
        }
        out.push('}');
        out.push_str(if i + 1 < results.len() { ",\n" } else { "\n" });
    }
    out.push_str("  ]\n}\n");
    out
}

/// Runs the command.
pub fn run(args: &TestArgs) -> ExitCode {
    if args.coverage && args.output.is_none() {
        eprintln!("manytalk test: --coverage needs -o <results.json>");
        return ExitCode::from(2);
    }
    let image = match ensure_image(args.image.as_deref(), "test") {
        Ok(image) => image,
        Err(message) => {
            eprintln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    let mut session = match Session::open(&image, false) {
        Ok(session) => session,
        Err(message) => {
            eprintln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    session.warn_if_pre_boot("test");
    let started_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let clock = Instant::now();
    let tests: Vec<TestMethod> = test_methods(&session)
        .into_iter()
        .filter(|t| {
            args.filter
                .as_deref()
                .is_none_or(|filter| t.name.contains(filter))
        })
        .collect();
    if tests.is_empty() {
        eprintln!("manytalk test: no test matches");
        return ExitCode::from(1);
    }
    let mut results = Vec::with_capacity(tests.len());
    let (mut passed, mut failed, mut errors) = (0usize, 0usize, 0usize);
    for test in &tests {
        let (status, message) = run_test(&mut session, test);
        match status {
            Status::Passed => {
                passed += 1;
                println!("{} ... ok", test.name);
            }
            Status::Failed => {
                failed += 1;
                println!(
                    "{} ... FAIL: {}",
                    test.name,
                    message.lines().next().unwrap_or("")
                );
            }
            Status::Error => {
                errors += 1;
                println!(
                    "{} ... ERROR: {}",
                    test.name,
                    message.lines().next().unwrap_or("")
                );
            }
        }
        results.push((test.name.clone(), status, message));
    }
    let transcript = session.reports.transcript.borrow();
    if !transcript.is_empty() {
        println!("transcript:");
        println!("{}", String::from_utf8_lossy(&transcript).trim_end());
    }
    drop(transcript);
    println!(
        "{} tests: {passed} passed, {failed} failed, {errors} errors ({:.3} s)",
        tests.len(),
        clock.elapsed().as_secs_f64()
    );
    if let Some(output) = &args.output
        && args.coverage
    {
        let json = results_json(
            &image.display().to_string(),
            &iso8601(started_at),
            clock.elapsed().as_millis(),
            &results,
        );
        if let Some(parent) = output.parent()
            && !parent.as_os_str().is_empty()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            eprintln!("manytalk test: cannot create {}: {error}", parent.display());
            return ExitCode::from(1);
        }
        if let Err(error) = std::fs::write(output, json) {
            eprintln!("manytalk test: cannot write {}: {error}", output.display());
            return ExitCode::from(1);
        }
        println!("results written to {}", output.display());
    }
    if failed + errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_iso_8601_utc() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso8601(1_792_229_400), "2026-10-17T09:30:00Z");
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        assert_eq!(json_string("\u{1}"), "\"\\u0001\"");
        let doc = results_json(
            "k.mtimage",
            "2026-10-17T09:30:00Z",
            12,
            &[
                ("P.C>>testA".into(), Status::Passed, String::new()),
                ("P.C>>testB".into(), Status::Failed, "boom".into()),
            ],
        );
        assert!(doc.contains("\"version\": 1"));
        assert!(doc.contains("{\"test\": \"P.C>>testA\", \"status\": \"passed\"}"));
        assert!(doc.contains("\"status\": \"failed\", \"message\": \"boom\"}"));
        assert!(doc.contains("\"mode\": \"reference\""));
    }
}
