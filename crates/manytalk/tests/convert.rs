//! The ADR-012 source commands on the built binary: `convert` (dry run, `--out`, `--in-place`,
//! idempotence, `--to-classic` round trip), `lint` (report, `--fix`; with ADR-013 the
//! keyword-per-facet selector rewrite and unknown plan names) and `inspect <corpus-dir>` (the
//! temporaries policy per package), and `build` naming the fix for classic code.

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

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manytalk-convert-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const CLASSIC: &str = "\"A class written in classic Smalltalk.\"
Class { #name : #Thing, #superclass : nil }

{ #category : #examples }
Thing >> sum: aCollection [
	| total count |
	total := 0.
	count := aCollection size.
	aCollection do: [ :each | total := total + each ].
	^ total / count
]

{ #category : #examples }
Thing >> spawn: aNumber [
	| doubled |
	doubled := aNumber * 2.
	^ [ doubled + 1 ] futureSnapshotting: #(doubled)
]
";

/// A one-package corpus under `dir` with the given manifest extra keys.
fn corpus(dir: &Path, manifest_extra: &str) -> PathBuf {
    let package = dir.join("Things");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(
        package.join("package.st"),
        format!("Package {{ #name : #Things{manifest_extra} }}\n"),
    )
    .unwrap();
    let file = package.join("Thing.class.st");
    std::fs::write(&file, CLASSIC).unwrap();
    file
}

#[test]
fn convert_marks_var_round_trips_and_is_idempotent() {
    let dir = temp_dir("convert");
    let file = corpus(&dir, "");
    let root = dir.to_str().unwrap();

    let dry = manytalk(&["convert", root]);
    assert!(dry.status.success(), "{}", stderr(&dry));
    let out = stdout(&dry);
    assert!(out.contains("1 marked `var`"), "{out}");
    assert!(out.contains("assignment inside block"), "{out}");
    assert!(out.contains("dry run"), "{out}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), CLASSIC);

    let verbose = manytalk(&["convert", root, "--verbose"]);
    assert!(
        stdout(&verbose).contains("Thing.class.st:6:4: var total (assignment inside block)"),
        "{}",
        stdout(&verbose)
    );

    let copy = dir.join("copy");
    let written = manytalk(&["convert", root, "--out", copy.to_str().unwrap()]);
    assert!(written.status.success(), "{}", stderr(&written));
    let converted = std::fs::read_to_string(copy.join("Things/Thing.class.st")).unwrap();
    assert!(converted.contains("| var total count |"), "{converted}");
    assert!(copy.join("Things/package.st").is_file());

    let in_place = manytalk(&["convert", root, "--in-place"]);
    assert!(in_place.status.success(), "{}", stderr(&in_place));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), converted);
    let again = manytalk(&["convert", root]);
    assert!(
        stdout(&again).contains("0 changed in 0 files"),
        "{}",
        stdout(&again)
    );

    let classic = dir.join("classic");
    let back = manytalk(&[
        "convert",
        root,
        "--to-classic",
        "--out",
        classic.to_str().unwrap(),
    ]);
    assert!(back.status.success(), "{}", stderr(&back));
    assert_eq!(
        std::fs::read_to_string(classic.join("Things/Thing.class.st")).unwrap(),
        CLASSIC
    );
    assert!(
        stdout(&back).contains("1 `var` markers removed"),
        "{}",
        stdout(&back)
    );

    // Usage errors.
    assert_eq!(manytalk(&["convert"]).status.code(), Some(2));
    assert_eq!(
        manytalk(&["convert", root, "--in-place", "--out", "x"])
            .status
            .code(),
        Some(2)
    );
    let help = manytalk(&["help", "convert"]);
    assert!(stdout(&help).contains("Usage: manytalk convert"));
}

#[test]
fn lint_reports_and_fixes_redundant_snapshot_plans() {
    let dir = temp_dir("lint");
    let file = corpus(&dir, "");
    let root = dir.to_str().unwrap();
    // Classic code does not compile under the default #immutable policy; build names the fix.
    let image = dir.join("things.mtimage");
    let built = manytalk(&["build", root, "-o", image.to_str().unwrap()]);
    assert_eq!(built.status.code(), Some(1));
    assert!(
        stderr(&built).contains("declare `| var total |`"),
        "{}",
        stderr(&built)
    );
    let linted = manytalk(&["lint", root]);
    assert_eq!(linted.status.code(), Some(1));
    assert!(
        stderr(&linted).contains("does not compile"),
        "{}",
        stderr(&linted)
    );

    assert!(manytalk(&["convert", root, "--in-place"]).status.success());
    let linted = manytalk(&["lint", root]);
    assert_eq!(linted.status.code(), Some(1), "{}", stdout(&linted));
    let report = stdout(&linted);
    assert!(
        report.contains(
            "Thing.class.st:17:40: redundant-snapshot: futureSnapshotting: names the immutable binding doubled; write future"
        ),
        "{report}"
    );
    let fixed = manytalk(&["lint", root, "--fix"]);
    assert!(fixed.status.success(), "{}", stderr(&fixed));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("^ [ doubled + 1 ] future\n"), "{text}");
    let clean = manytalk(&["lint", root]);
    assert!(clean.status.success(), "{}", stdout(&clean));
    assert!(stdout(&clean).contains("0 redundant snapshot plans"));
    assert!(stdout(&manytalk(&["help", "lint"])).contains("Usage: manytalk lint"));
}

/// Plans in the keyword-per-facet style of the specification and the M2 façades (ADR-013,
/// compatibility row 31), and a literal plan with a name its block does not capture.
const PLANS: &str = "\"Plans written one keyword per facet.\"
Class { #name : #Planner, #superclass : nil }

{ #category : #examples }
Planner >> spawn: aNumber into: aReceiver [
	| var total |
	total := aNumber.
	^ self
		execute: [ total + 1 ]
		snapshotting: #(total)
		transferTo: aReceiver
]

{ #category : #examples }
Planner >> generate [
	| var count |
	count := 0.
	^ self on: [ :yielder | yielder yield: count ] snapshotting: #(count) capacity: 4
]

{ #category : #examples }
Planner >> plain [
	^ [ 3 ] futureSnapshotting: #()
]

{ #category : #examples }
Planner >> unknown [
	| var count |
	count := 0.
	^ [ count ] futureUnder: #(count nope)
]
";

#[test]
fn lint_rewrites_plan_selectors_and_reports_unknown_names() {
    let dir = temp_dir("plans");
    let package = dir.join("Planners");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(
        package.join("package.st"),
        "Package { #name : #Planners }\n",
    )
    .unwrap();
    let file = package.join("Planner.class.st");
    std::fs::write(&file, PLANS).unwrap();
    let root = dir.to_str().unwrap();

    let linted = manytalk(&["lint", root]);
    assert_eq!(linted.status.code(), Some(1), "{}", stderr(&linted));
    let report = stdout(&linted);
    for expected in [
        "Planner.class.st:10:3: plan-selector: execute:snapshotting:transferTo: puts the plan in the selector (ADR-013: one under: argument); write execute:transferTo:under: #(total)",
        "Planner.class.st:18:49: plan-selector: on:snapshotting:capacity: puts the plan in the selector (ADR-013: one under: argument); write (on:under: #(count)) capacity:",
        "Planner.class.st:23:10: plan-selector: futureSnapshotting: puts the plan in the selector (ADR-013: one under: argument); write future",
        "Planner.class.st:30:27: unknown-snapshot: futureUnder: names nope, which the block does not capture (InvalidCapture at run time)",
        "0 redundant snapshot plans, 1 plan with unknown names, 3 keyword-per-facet plan selectors",
    ] {
        assert!(report.contains(expected), "{expected}\n{report}");
    }

    // --fix rewrites the selectors; the unknown name stays, so the exit status is 1.
    let fixed = manytalk(&["lint", root, "--fix"]);
    assert_eq!(fixed.status.code(), Some(1), "{}", stdout(&fixed));
    assert!(
        stdout(&fixed).contains("fixed 3 plan(s) in 1 file(s)"),
        "{}",
        stdout(&fixed)
    );
    assert!(
        stdout(&fixed).contains("1 finding(s) remain"),
        "{}",
        stdout(&fixed)
    );
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains(
            "\t^ self\n\t\texecute: [ total + 1 ]\n\t\ttransferTo: aReceiver\n\t\tunder: #(total)\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "\t^ (self on: [ :yielder | yielder yield: count ] under: #(count)) capacity: 4\n"
        ),
        "{text}"
    );
    assert!(text.contains("\t^ [ 3 ] future\n"), "{text}");
    assert!(text.contains("futureUnder: #(count nope)"), "{text}");
    let again = manytalk(&["lint", root]);
    assert!(
        stdout(&again).contains("0 keyword-per-facet plan selectors"),
        "{}",
        stdout(&again)
    );
}

#[test]
fn inspect_reports_the_temporaries_policy_per_package() {
    let dir = temp_dir("inspect");
    corpus(&dir, ", #temporaries : #classic");
    let root = dir.to_str().unwrap();
    let inspected = manytalk(&["inspect", root]);
    assert!(inspected.status.success(), "{}", stderr(&inspected));
    let out = stdout(&inspected);
    assert!(out.contains("Things"), "{out}");
    assert!(out.contains("#classic"), "{out}");
    assert!(out.contains("1 under #classic: Things"), "{out}");
    // Under #classic the unconverted code builds.
    let image = dir.join("things.mtimage");
    let built = manytalk(&["build", root, "-o", image.to_str().unwrap(), "--no-boot"]);
    assert!(
        !stderr(&built).contains("ADR-012"),
        "a classic package must compile its plain temporaries as cells: {}",
        stderr(&built)
    );
    // The repository corpus is all #immutable.
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if repository.is_dir() {
        let out = stdout(&manytalk(&["inspect", repository.to_str().unwrap()]));
        assert!(out.contains("(0 under #classic)"), "{out}");
        assert!(out.contains("Kernel-Objects"), "{out}");
    }
}
