//! The benches' support as ADR-027 C.2, C.5 and C.6 change it (slice WS-P5.1), tested here: the
//! benches are `harness = false`, so their support is included by its path, as `bench_clock.rs`
//! includes its clock.
//!
//! - C.2: the scaling section's runner, [`support::bracketed_rounds`], over a stub doit and scripted
//!   readings — a busy first try repeated, the second kept unmarked.
//! - C.5: the soak's composition, [`support::image::soak_pass`], over a stub runner whose class run
//!   ends at the step budget — every test counted, those run apart named.
//! - C.6: the `- doit:` line's format, its command line's length and its environment's size.
//! - The scaling's bodies (`--bodies`, the integrator's ruling for C.2): which bodies a run measures.

#[path = "../benches/support/mod.rs"]
mod support;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::process::Command;

use support::image::{SoakRun, doit_line, invocation_size, label_of, soak_pass};
use support::{Args, Bracketer, bracketed_rounds, wants_body};

thread_local! {
    /// The scripted readings, in per cent, the bracketer reads in turn.
    static SCRIPT: RefCell<VecDeque<f64>> = const { RefCell::new(VecDeque::new()) };
}

fn scripted() -> f64 {
    SCRIPT.with(|s| s.borrow_mut().pop_front().expect("a scripted reading"))
}

fn script(readings: &[f64]) {
    SCRIPT.with(|s| *s.borrow_mut() = readings.iter().copied().collect());
}

#[test]
fn a_busy_first_try_is_repeated_and_the_second_kept_unmarked() {
    // One doit, one round: the warm-up reads nothing; the first try reads 7 % before it (busy:
    // at the owner's 5 % or more) and 1 % after, so it is repeated; the repeat starts at that 1 %
    // and reads 1 % after: kept, unmarked.
    script(&[7.0, 1.0, 1.0]);
    let mut br = Bracketer::scripted(2, scripted);
    let mut calls = 0;
    let (medians, brackets) = bracketed_rounds(&mut br, 1, &["doit"], |_| {
        calls += 1;
        vec![f64::from(calls) * 10.0, 5.0]
    });
    assert_eq!(calls, 3, "the warm-up, the first try and its repeat");
    assert_eq!(
        medians,
        vec![vec![30.0, 5.0]],
        "the repeat's values are kept"
    );
    let kept = brackets[0][0];
    assert_eq!((kept.before, kept.after, kept.tries), (1.0, 1.0, 2));
    assert!(!kept.marked());
    assert_eq!(kept.shown(), "1.0/1.0×2");
    assert_eq!(
        support::brackets_summary(&brackets[0]),
        "1 runs, 1 repeated, 0 kept marked; readings 1.0 to 1.0 %"
    );
    SCRIPT.with(|s| assert!(s.borrow().is_empty(), "every reading read"));
}

#[test]
fn the_rounds_alternate_the_doits_and_keep_a_run_marked_when_every_try_was() {
    // Two doits, two rounds, two tries a run: the readings chain, each run's after the next one's
    // before; doit b's second run reads 6 % after both tries and is kept marked.
    script(&[1.0, 1.0, 1.0, 1.0, 6.0, 6.0]);
    let mut br = Bracketer::scripted(2, scripted);
    let mut order = Vec::new();
    let (medians, brackets) = bracketed_rounds(&mut br, 2, &["a", "b"], |doit| {
        order.push(*doit);
        vec![if *doit == "a" { 1.0 } else { 2.0 }]
    });
    assert_eq!(order, ["a", "b", "a", "b", "a", "b", "b"]);
    assert_eq!(medians, vec![vec![1.0], vec![2.0]]);
    let last = brackets[1][1];
    assert_eq!((last.tries, last.marked()), (2, true));
    assert_eq!(last.shown(), "**6.0/6.0**×2");
}

#[test]
fn a_class_run_that_spends_the_step_budget_is_followed_by_its_tests_apart() {
    // Three classes; the second's run ends at the step budget, its three tests then each in a run
    // of their own, the third of them failing otherwise; the third class fails otherwise too.
    let mut runs = Vec::new();
    let pass = soak_pass(3, |run| {
        runs.push(run);
        match run {
            SoakRun::Class(1) => Ok(vec![4.0, 1.0, 100.0, 2.0, 500.0]),
            SoakRun::Class(2) => {
                Err("manytalk run: step budget exhausted; the expression does not finish".into())
            }
            SoakRun::Count(2) => Ok(vec![3.0]),
            SoakRun::Test(2, 3) => Err("an unhandled TestFailure\nmore".into()),
            SoakRun::Test(2, _) => Ok(vec![1.0, 0.0, 10.0, 1.0, 50.0]),
            SoakRun::Class(3) => Err("answered: something else".into()),
            other => panic!("not asked: {other:?}"),
        }
    });
    assert_eq!(
        runs,
        [
            SoakRun::Class(1),
            SoakRun::Class(2),
            SoakRun::Count(2),
            SoakRun::Test(2, 1),
            SoakRun::Test(2, 2),
            SoakRun::Test(2, 3),
            SoakRun::Class(3),
        ]
    );
    assert_eq!(
        (
            pass.tests,
            pass.bad,
            pass.ms,
            pass.collections,
            pass.pause_us
        ),
        (6.0, 1.0, 120.0, 4.0, 600.0),
        "the first class's four tests and the two of the second that answered"
    );
    assert_eq!((pass.apart, pass.apart_classes.clone()), (2, vec![2]));
    assert_eq!(
        pass.failed,
        [
            "class 2, test 3: an unhandled TestFailure",
            "class 3: answered: something else"
        ]
    );
}

#[test]
fn a_pass_without_a_budget_end_runs_one_run_a_class() {
    let mut runs = 0;
    let pass = soak_pass(2, |_| {
        runs += 1;
        Ok(vec![2.0, 0.0, 30.0, 1.0, 100.0])
    });
    assert_eq!(runs, 2);
    assert_eq!((pass.tests, pass.apart), (4.0, 0));
    assert!(pass.apart_classes.is_empty() && pass.failed.is_empty());
}

#[test]
fn a_doit_line_names_its_command_lines_length_and_its_environments_size() {
    let mut command = Command::new("manytalk");
    command
        .args(["run", "--eval", "3 + 4"])
        .env("MT_PAD", "xxxx")
        .env_remove("MT_NOT_SET_ANYWHERE");
    let (argv, env) = invocation_size(&command);
    // "manytalk", "run", "--eval", "3 + 4", each with its NUL.
    assert_eq!(argv, 9 + 4 + 7 + 6);
    let inherited: usize = std::env::vars_os()
        .filter(|(k, _)| k != "MT_PAD")
        .map(|(k, v)| k.len() + v.len() + 2)
        .sum();
    assert_eq!(env, inherited + "MT_PAD=xxxx".len() + 1);
    let label = label_of("3 + 4");
    assert_eq!(label.len(), 16);
    assert_eq!(
        doit_line(&label, 26, 1234, ""),
        format!("- doit: {label} argv=26 env=1234")
    );
    assert_eq!(
        doit_line(
            &label,
            26,
            1234,
            "cycles:u=12 clock=5400 min=5390 cpus=5 samples=3"
        ),
        format!(
            "- doit: {label} argv=26 env=1234 cycles:u=12 clock=5400 min=5390 cpus=5 samples=3"
        )
    );
    // A larger environment: the size grows by the variable's bytes.
    command.env("MT_PAD", "x".repeat(1284));
    assert_eq!(invocation_size(&command).1, env + 1280);
}

#[test]
fn the_scaling_measures_the_bodies_bodies_names() {
    let args = |bodies: Option<&str>| Args {
        quick: false,
        warm: false,
        runs: 1,
        only: vec!["scaling".into()],
        options: bodies
            .map(|b| vec![("bodies".to_string(), b.to_string())])
            .unwrap_or_default(),
    };
    for name in ["1 µs", "10 µs", "100 µs"] {
        assert!(wants_body(&args(None), name), "every body without --bodies");
    }
    let some = args(Some("10, 100"));
    assert!(!wants_body(&some, "1 µs"));
    assert!(wants_body(&some, "10 µs") && wants_body(&some, "100 µs"));
    assert!(
        !wants_body(&args(Some("1")), "10 µs"),
        "a body by its whole number"
    );
}
