//! The ADR-012 and ADR-014 source commands on the built binary: `convert` (dry run, `--out`,
//! `--in-place`, idempotence, `--to-classic` round trip, for temporaries and class-side
//! declarations), `lint` (report, `--fix`; with ADR-013 the keyword-per-facet selector rewrite and
//! unknown plan names) and `inspect <corpus-dir>` (the temporaries and class-variables policies
//! per package), and `build` naming the fix for classic code.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

fn manytalk(args: &[&str]) -> Output {
    common::manytalk_command()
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
        format!("\"Things to convert and lint.\"\nPackage {{ #name : #Things{manifest_extra} }}\n"),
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

const CLASS_SIDE: &str = "\"A class with classic class-side state.\"
Class { #name : #Registry, #superclass : nil, #classVars : [ 'Default', 'Count' ], #classInstVars : [ 'cache' ] }

{ #category : #'class initialization' }
Registry class >> initialize [
	Default := 1.
	Count := 0
]

{ #category : #counting }
Registry class >> bump [
	Count := Count + 1.
	cache := Count
]
";

#[test]
fn convert_marks_class_side_variables_assigned_outside_initialize() {
    // ADR-014 §6: `var` on the class-side variables a method assigns outside the class-side
    // initialize; the rest stay constants, sealed after the boot phase.
    let dir = temp_dir("class-side");
    let package = dir.join("Things");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(package.join("package.st"), "Package { #name : #Things }\n").unwrap();
    let file = package.join("Registry.class.st");
    std::fs::write(&file, CLASS_SIDE).unwrap();
    let root = dir.to_str().unwrap();

    let dry = manytalk(&["convert", root]);
    assert!(dry.status.success(), "{}", stderr(&dry));
    let out = stdout(&dry);
    assert!(
        out.contains("class-side variables: 2 marked `var` (assigned outside the class-side initialize), 1 left constants"),
        "{out}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), CLASS_SIDE);
    let verbose = stdout(&manytalk(&["convert", root, "--verbose"]));
    assert!(
        verbose.contains("Registry.class.st:2:73: var Count (class variable assigned outside the class-side initialize, in Registry class >> bump at "),
        "{verbose}"
    );
    assert!(
        verbose.contains("var cache (class-side instance variable assigned outside the class-side initialize, in Registry class >> bump at "),
        "{verbose}"
    );

    let in_place = manytalk(&["convert", root, "--in-place"]);
    assert!(in_place.status.success(), "{}", stderr(&in_place));
    let converted = std::fs::read_to_string(&file).unwrap();
    assert!(
        converted
            .contains("#classVars : [ 'Default', 'var Count' ], #classInstVars : [ 'var cache' ]"),
        "{converted}"
    );
    let again = stdout(&manytalk(&["convert", root]));
    assert!(again.contains("0 changed in 0 files"), "{again}");
    assert!(
        again.contains("class-side variables: 0 marked `var`"),
        "{again}"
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
        std::fs::read_to_string(classic.join("Things/Registry.class.st")).unwrap(),
        CLASS_SIDE
    );
    assert!(
        stdout(&back).contains("class-side variables: 2 `var` markers removed"),
        "{}",
        stdout(&back)
    );
    assert!(stdout(&manytalk(&["help", "convert"])).contains("class-side `initialize`"));

    // The policy of ADR-014 §6 is reported per package.
    std::fs::write(
        package.join("package.st"),
        "Package { #name : #Things, #classVariables : #classic }\n",
    )
    .unwrap();
    let inspected = stdout(&manytalk(&["inspect", root]));
    assert!(
        inspected.contains("class variables:  1 package(s) under #classic: Things"),
        "{inspected}"
    );
    assert!(
        inspected.contains("var class-side:     2 (Registry.Count Registry.cache)"),
        "{inspected}"
    );
    // ADR-021 F.1: one line per form, the rule after the name when there is one.
    assert!(inspected.contains("local class-side:   0"), "{inspected}");
    assert!(inspected.contains("dynamic class-side: 0"), "{inspected}");
    assert!(inspected.contains("once class-side:    0"), "{inspected}");
    let noted = stdout(&manytalk(&["convert", root]));
    assert!(
        noted.contains("declare #classVariables : #classic"),
        "{noted}"
    );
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

#[test]
fn lint_notes_the_variables_that_the_rounds_of_a_loop_shared() {
    let dir = temp_dir("lint-loops");
    let package = dir.join("Loops");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(
        package.join("package.st"),
        "\"Loops.\"\nPackage { #name : #Loops }\n",
    )
    .unwrap();
    std::fs::write(
        package.join("Looper.class.st"),
        "\"Loops.\"\nClass { #name : #Looper, #superclass : nil }\n\n{ #category : #a }\nLooper >> keep: all [\n\t1 to: 3 do: [ :i | | var t | t := i. all add: [ t ] ].\n\t1 to: 3 do: [ :i | | var u | u := i. all add: u ]\n]\n",
    )
    .unwrap();
    let root = dir.to_str().unwrap();
    let quiet = manytalk(&["lint", root]);
    assert!(quiet.status.success(), "{}", stdout(&quiet));
    assert!(!stdout(&quiet).contains("loop"), "{}", stdout(&quiet));
    let noted = manytalk(&["lint", root, "--loop-variables"]);
    assert!(noted.status.success(), "a note is no finding");
    let report = stdout(&noted);
    assert!(
        report.contains(
            "Looper.class.st:6:27: loop-variable: note: all rounds of the loop shared `t`"
        ),
        "{report}"
    );
    assert!(report.contains("1 variable(s) of loops noted"), "{report}");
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
        "\"Plans to lint.\"\nPackage { #name : #Planners }\n",
    )
    .unwrap();
    let file = package.join("Planner.class.st");
    std::fs::write(&file, PLANS).unwrap();
    let root = dir.to_str().unwrap();

    let linted = manytalk(&["lint", root]);
    assert_eq!(linted.status.code(), Some(1), "{}", stderr(&linted));
    let report = stdout(&linted);
    for expected in [
        "Planner.class.st:10:3: plan-selector: execute:snapshotting:transferTo: puts the plan in the selector, not in one under: argument; write execute:transferTo:under: #(total)",
        "Planner.class.st:18:49: plan-selector: on:snapshotting:capacity: puts the plan in the selector, not in one under: argument; write (on:under: #(count)) capacity:",
        "Planner.class.st:23:10: plan-selector: futureSnapshotting: puts the plan in the selector, not in one under: argument; write future",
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

const M4_PLANS: &str = "\"Plans written with the specification's illustrative M4 selectors.\"
Class { #name : #Grower, #superclass : nil }

{ #category : #examples }
Grower >> grow: aScope slot: aFootprint into: aRegion [
	^ aScope
		fork: [ :authority | authority ]
		borrowing: { BorrowRequest exclusive: aFootprint }
		allocating: { AllocationRequest into: aRegion named: #growth }
]

{ #category : #examples }
Grower >> children: aPlan allocating: growth [
	^ aPlan
		parallelCollect: [ :childPlan :authority | childPlan ]
		allocatingFrom: growth
		named: #growth
]

{ #category : #examples }
Grower >> copy: input into: buffer ranges: ranges [
	^ input
		parallelDo: [ :partition :authority | buffer at: partition put: (input at: partition) ]
		snapshotting: #(buffer input)
		borrowingDisjoint: ranges
]

{ #category : #examples }
Grower >> build: aPlan growth: growth [
	\"Not an operation: the lease is an ordinary argument (spec 4.22.11).\"
	^ self children: aPlan allocating: growth
]
";

/// The stand-ins of the request classes the rewritten plans name (the corpus defines them in
/// Kernel-Ownership).
const M4_REQUESTS: &str = "\"Stand-ins of the plan requests.\"
Class { #name : #BorrowRequest, #superclass : nil }

{ #category : #requests }
BorrowRequest class >> exclusive: aFootprint [
	^ aFootprint
]

{ #category : #requests }
BorrowRequest class >> exclusiveEach: footprints [
	^ footprints
]
";

const M4_ALLOCATIONS: &str = "\"Stand-ins of the plan requests.\"
Class { #name : #AllocationRequest, #superclass : nil }

{ #category : #requests }
AllocationRequest class >> into: aRegion named: aSymbol [
	^ aRegion
]

{ #category : #requests }
AllocationRequest class >> fromLease: aLease named: aSymbol [
	^ aLease
]
";

#[test]
fn lint_rewrites_the_specifications_m4_plan_selectors() {
    let dir = temp_dir("m4-plans");
    let package = dir.join("Growers");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(
        package.join("package.st"),
        "\"M4 plans to lint.\"\nPackage { #name : #Growers }\n",
    )
    .unwrap();
    let file = package.join("Grower.class.st");
    std::fs::write(&file, M4_PLANS).unwrap();
    std::fs::write(package.join("BorrowRequest.class.st"), M4_REQUESTS).unwrap();
    std::fs::write(package.join("AllocationRequest.class.st"), M4_ALLOCATIONS).unwrap();
    let root = dir.to_str().unwrap();

    let linted = manytalk(&["lint", root]);
    assert_eq!(linted.status.code(), Some(1), "{}", stderr(&linted));
    let report = stdout(&linted);
    for expected in [
        "Grower.class.st:8:3: plan-selector: fork:borrowing:allocating: puts the plan in the selector, not in one under: argument; write fork:under: (BorrowRequest exclusive: aFootprint) , (AllocationRequest into: aRegion named: #growth)",
        "Grower.class.st:16:3: plan-selector: parallelCollect:allocatingFrom:named: puts the plan in the selector, not in one under: argument; write parallelCollect:under: (AllocationRequest fromLease: growth named: #growth)",
        "Grower.class.st:24:17: redundant-snapshot: parallelDo:snapshotting:borrowingDisjoint: names the immutable bindings buffer, input; write parallelDo:under: (BorrowRequest exclusiveEach: ranges)",
        "Grower.class.st:24:3: plan-selector: parallelDo:snapshotting:borrowingDisjoint: puts the plan in the selector, not in one under: argument; write parallelDo:under: (BorrowRequest exclusiveEach: ranges)",
        "1 redundant snapshot plan, 0 plans with unknown names, 3 keyword-per-facet plan selectors",
    ] {
        assert!(report.contains(expected), "{expected}\n{report}");
    }
    assert!(!report.contains("children:allocating:"), "{report}");

    // --fix rewrites every one; nothing remains.
    let fixed = manytalk(&["lint", root, "--fix"]);
    assert_eq!(fixed.status.code(), Some(0), "{}", stdout(&fixed));
    assert!(
        stdout(&fixed).contains("fixed 3 plan(s) in 1 file(s)"),
        "{}",
        stdout(&fixed)
    );
    let text = std::fs::read_to_string(&file).unwrap();
    for expected in [
        "\t^ aScope\n\t\tfork: [ :authority | authority ]\n\t\tunder: (BorrowRequest exclusive: aFootprint) , (AllocationRequest into: aRegion named: #growth)\n]",
        "\t^ aPlan\n\t\tparallelCollect: [ :childPlan :authority | childPlan ]\n\t\tunder: (AllocationRequest fromLease: growth named: #growth)\n]",
        "\t^ input\n\t\tparallelDo: [ :partition :authority | buffer at: partition put: (input at: partition) ]\n\t\tunder: (BorrowRequest exclusiveEach: ranges)\n]",
        "\t^ self children: aPlan allocating: growth\n]",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }
    let again = manytalk(&["lint", root]);
    assert_eq!(again.status.code(), Some(0), "{}", stdout(&again));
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
        !stderr(&built).contains("| var "),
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

const BOUNDARIES: &str = "\"A boundary operation and its callers (slice A13).\"
Class { #name : #IdentityObject, #superclass : nil }

{ #category : #operations }
IdentityObject >> spawn: aBlock [
	<boundaryBlock: 1 kind: #independent>
	^ aBlock
]
";

const SAVINGS: &str = "\"Callers of a boundary operation.\"
Class { #name : #Savings, #superclass : #IdentityObject, #instVars : [ 'balance' ] }

{ #category : #examples }
Savings >> naive [
	^ self spawn: [ balance * 2 ]
]

{ #category : #examples }
Savings >> counted [
	| var count |
	count := 1.
	^ self spawn: [ count + 1 ]
]

{ #category : #examples }
Savings >> bound [
	| amount |
	amount := balance.
	^ self spawn: [ amount * 2 ]
]

{ #category : #examples }
Savings >> rejected [
	<expectsBoundaryRejection>
	^ self spawn: [ balance ]
]

{ #category : #examples }
Savings >> several [
	| a |
	a := self spawn: [ balance ].
	self spawn: [ balance + 1 ].
	^ self spawn: [ balance + a ]
]
";

#[test]
fn build_warns_and_lint_reports_boundary_captures() {
    let dir = temp_dir("boundaries");
    let package = dir.join("Boundaries");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(
        package.join("package.st"),
        "\"Boundary captures to lint.\"\nPackage { #name : #Boundaries }\n",
    )
    .unwrap();
    std::fs::write(package.join("IdentityObject.class.st"), BOUNDARIES).unwrap();
    std::fs::write(package.join("Savings.class.st"), SAVINGS).unwrap();
    let root = dir.to_str().unwrap();

    let linted = manytalk(&["lint", root]);
    assert_eq!(linted.status.code(), Some(1), "{}", stderr(&linted));
    let report = stdout(&linted);
    for expected in [
        "Savings.class.st:6:16: boundary-capture: Savings >> naive: the block of #spawn: captures self (through balance); a Savings owned by a process or an actor cannot cross the boundary",
        "Savings.class.st:13:16: boundary-capture: Savings >> counted: the block of #spawn: captures the var cell count without a snapshot",
        // Three warnings of one method, their positions counted in one pass (slice WS-K78).
        "Savings.class.st:32:19: boundary-capture: Savings >> several: the block of #spawn: captures self",
        "Savings.class.st:33:14: boundary-capture: Savings >> several: the block of #spawn: captures self",
        "Savings.class.st:34:16: boundary-capture: Savings >> several: the block of #spawn: captures self",
        "0 keyword-per-facet plan selectors, 5 boundary captures",
    ] {
        assert!(report.contains(expected), "{expected}\n{report}");
    }
    assert!(!report.contains(">> bound:"), "{report}");
    assert!(!report.contains(">> rejected:"), "{report}");

    let image = dir.join("boundaries.mtimage");
    let built = manytalk(&["build", root, "-o", image.to_str().unwrap(), "--no-boot"]);
    let errors = stderr(&built);
    assert!(
        errors.contains("warning: ") && errors.contains("Savings >> naive: the block of #spawn:"),
        "{errors}"
    );
    assert!(
        stdout(&built).contains("0 errors, 5 warnings"),
        "{}",
        stdout(&built)
    );
}
