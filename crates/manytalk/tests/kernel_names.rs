//! The kernel's classes that the runtime knows by their global name (`mt_interp`'s
//! `kernel_classes`; ADR-014's amendment on the runtime's own names; spec §28.2, §28.3): a program
//! that binds such a name to something else, or removes it, changes nothing in what the runtime does.
//! Before, a removed `RegionSealed` or `TransactionEffectError` ended the run with a fatal error, a
//! rebound `Warning` let a transaction run without end, and the others gave wrong answers.
//!
//! Each row of [`ROWS`] is a program that brings the runtime to its class. It runs three times, in a
//! process of its own: with the name as it is, bound to `Object`, and removed. The programs hold the
//! classes that they name themselves in temporaries, since Smalltalk code follows the binding.

mod common;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long a program may take. One that goes on is ended and fails the test.
const LIMIT: Duration = Duration::from_secs(120);

/// A scratch directory of this file's tests.
fn scratch() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir =
            std::env::temp_dir().join(format!("manytalk-kernel-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    })
}

/// The kernel's sources, or `None` where they are not beside the crate.
fn corpus() -> Option<PathBuf> {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    Some(corpus)
}

/// The kernel image, built once for every test of the file, or `None` without a corpus.
fn kernel() -> Option<&'static Path> {
    static KERNEL: OnceLock<Option<PathBuf>> = OnceLock::new();
    KERNEL
        .get_or_init(|| {
            let corpus = corpus()?;
            let image = scratch().join("kernel.mtimage");
            if common::kernel_from_check(&image) {
                return Some(image);
            }
            let (corpus, to) = (corpus.to_str().unwrap(), image.to_str().unwrap());
            let (built, out) = finish(&["build", corpus, "-o", to]);
            assert!(built, "{out}");
            Some(image)
        })
        .as_deref()
}

/// Runs `manytalk` with `args`: whether it succeeded, and what it wrote. It may take [`LIMIT`].
fn finish(args: &[&str]) -> (bool, String) {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let to = scratch().join(format!("out-{}", COUNT.fetch_add(1, Ordering::Relaxed)));
    let out = std::fs::File::create(&to).unwrap();
    let mut child = common::manytalk_command()
        .args(args)
        .env_remove("MANYTALK_GC_STRESS")
        .stdin(Stdio::null())
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .spawn()
        .expect("the manytalk binary runs");
    let begun = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if begun.elapsed() > LIMIT {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("no end within {LIMIT:?}: {args:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let written = String::from_utf8_lossy(&std::fs::read(&to).unwrap()).into_owned();
    let _ = std::fs::remove_file(&to);
    (status.success(), written)
}

/// Evaluates `doit` on the image and answers the last line it wrote, its value printed.
fn run(image: &Path, doit: &str) -> String {
    run_in(image, &[], doit)
}

/// [`run`] with the options `mode` of `manytalk run`.
fn run_in(image: &Path, mode: &[&str], doit: &str) -> String {
    let image = image.to_str().unwrap();
    let (ended, out) = finish(&[&["run", "--image", image], mode, &["--eval", doit]].concat());
    assert!(ended, "{doit}: {out}");
    out.lines().last().unwrap_or_default().trim().to_owned()
}

/// A program: the name it is about, its temporaries, what it does before the name changes, what it
/// answers afterwards, and a part of that answer, which an exception's class and text begin.
struct Row(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// The programs. `InvalidSchedule` and `AllocationDomain` have none with the name bound to something
/// else ([`BY_SMALLTALK`]): there Smalltalk code of the kernel meets the name first.
const ROWS: &[Row] = &[
    Row(
        "Actor",
        "k",
        "k := Actor",
        "(k spawn: SharedStorageManagerFixture) state",
        "#accepting",
    ),
    Row(
        "AllocationDomain",
        "r",
        "r := OwnedRegion create",
        "TaskScope run: [ :scope | (scope fork: [ :mine | [ (mine allocationNamed: #g) allocateDuring: [ (mine allocationNamed: #g) return. #returned ] ] on: OwnershipError do: [ :e | e return: #refused ] ] under: (AllocationRequest into: r named: #g)) value ]",
        "#refused",
    ),
    Row(
        "Association",
        "k",
        "k := ConformanceBuiltPartsTest >> #testALiveDefaultLeaseRefusesTheRegistration",
        "k pragmas size",
        "1",
    ),
    Row(
        "BorrowConflict",
        "r a f t",
        "r := OwnedRegion create. a := r allocateDuring: [ Array new: 2 ]. f := r registerRangeOf: a from: 1 length: 1. t := SharedStorage size: 1 initial: 0",
        "TaskScope run: [ :scope | | seen | scope fork: [ [ (t at: 1) = 1 ] whileFalse: [ Processor yield ] ] under: (BorrowRequest readOnly: f). seen := [ r unregister: f. #accepted ] on: exception do: [ :e | e return: e class name ]. t at: 1 put: 1. scope join. seen ]",
        "#BorrowConflict",
    ),
    Row(
        "CapturePlan",
        "k",
        "k := 1",
        "[ :x | | var n | n := x. ([ n + 1 ] futureUnder: #(n)) value ] value: k",
        "2",
    ),
    Row(
        "Class",
        "k",
        "k := SharedStorageManagerFixture",
        "k primUpdate: { #comment -> 'changed' }. k comment",
        "changed",
    ),
    Row(
        "CompilationError",
        "k",
        "k := Compiler",
        "k evaluate: '3 +'",
        "CompilationError: ",
    ),
    Row(
        "Error",
        "k",
        "k := 0",
        "TaskScope run: [ :scope | 1 / k ]",
        "ScopeFailure: ",
    ),
    Row("Exception", "k", "k := 0", "1 / k", "ZeroDivide: "),
    Row(
        "ExceptionEscapeSchema",
        "k",
        "k := 0",
        "Transaction atomic: [ 1 / k ]",
        "ZeroDivide: ",
    ),
    Row(
        "FootprintDescriptor",
        "k",
        "k := SharedStorage managedSize: 2 initial: 0",
        "{ k footprint basicSize. (k registerRangeFrom: 1 length: 1) isValid }",
        "#(2 true)",
    ),
    Row(
        "IdentityDictionary",
        "k",
        "k := Array",
        "k methodDictionary class name",
        "#IdentityDictionary",
    ),
    Row(
        "IdentityObject",
        "k",
        "k := IdentityObject",
        "k isAbstract",
        "true",
    ),
    Row(
        "Interval",
        "k",
        "k := 1 to: 3",
        "(k parallelCollect: [ :i | i * 2 ]) asArray",
        "#(2 4 6)",
    ),
    Row(
        "InvalidAnswer",
        "f k",
        "f := [ [ Error signal: 'no entry' ] withRestart: #useNumber offering: { #number -> #scalar } do: [ :number | number ] ] futureSupervised. k := f awaitOutcomeOrOffer",
        "[ k answer: #useOther with: 1 ] ensure: [ k answer: #useNumber with: 1 ]",
        "InvalidAnswer: ",
    ),
    Row(
        "InvalidArgument",
        "k",
        "k := WeakArray new: 1",
        "k basicAt: 1 put: 3",
        "InvalidArgument: ",
    ),
    Row(
        "InvalidDeclaration",
        "k",
        "k := SharedStorageManagerFixture",
        "k primUpdate: { #nonsense -> 1 }",
        "InvalidDeclaration: ",
    ),
    Row(
        "InvalidFootprint",
        "k",
        "k := (SharedStorage managedSize: 1 initial: 0) footprint",
        "#(1 2) parallelCollect: [ :i | i ] under: (BorrowRequest exclusiveEach: { k. k })",
        "InvalidFootprint: ",
    ),
    Row(
        "InvalidPriority",
        "t",
        "t := Task execute: [ 1 ]",
        "t priority: 99",
        "InvalidPriority: ",
    ),
    Row(
        "InvalidSchedule",
        "k",
        "k := ScheduleScript",
        "k new primInstall: #script checkpoints: #(1 2) orders: #(3)",
        "InvalidSchedule: ",
    ),
    Row(
        "Notification",
        "k",
        "k := Notification",
        "Transaction atomic: [ k new signal: 'n'. 5 ]",
        "5",
    ),
    Row(
        "Object",
        "k",
        "k := Object",
        "{ k isAbstract. Smalltalk allClasses size > 500 }",
        "#(true true)",
    ),
    Row(
        "OwnershipError",
        "k",
        "k := SharedRegion create",
        "TransferUnit define: k",
        "OwnershipError: ",
    ),
    Row(
        "PackageManager",
        "k",
        "k := 3",
        "Smalltalk at: #Fresh put: k",
        "3",
    ),
    Row(
        "ProducerCancelled",
        "t",
        "t := Task execute: [ [ true ] whileTrue: [ Processor yield ] ]",
        "t cancel. t observation value",
        "ProducerCancelled: ",
    ),
    Row(
        "ProtectedSemanticsError",
        "k m",
        "k := Association. m := Compiler compile: 'hash ^ 3' in: Association classified: #checks",
        "k addSelector: #hash withMethod: m",
        "ProtectedSemanticsError: ",
    ),
    Row(
        "RegionControl",
        "r a",
        "r := OwnedRegion create. a := r allocateDuring: [ Array new: 2 ]",
        "{ (r registerRangeOf: a from: 1 length: 1) isValid. OwnedRegion create registeredFootprints size. SharedRegion create registeredFootprints size }",
        "#(true 0 0)",
    ),
    Row(
        "RegionDescriptor",
        "r",
        "r := OwnedRegion create",
        "{ (OwnedRegion create allocateDuring: [ Array new: 2 ]) size. (SharedRegion create allocateDuring: [ Array new: 2 ]) size. TaskScope run: [ :scope | (scope fork: [ :mine | (mine allocationNamed: #g) allocateDuring: [ AllocationDomain defaultLease isNil ] ] under: (AllocationRequest into: r named: #g)) value ] }",
        "#(2 2 false)",
    ),
    Row(
        "RegionSealed",
        "r a",
        "r := OwnedRegion create. a := r allocateDuring: [ Array new: 1 ]. TransferUnit define: r",
        "r registerRangeOf: a from: 1 length: 1",
        "RegionSealed: ",
    ),
    Row(
        "RegionSealed",
        "r t",
        "r := OwnedRegion create. TransferUnit define: r. t := SharedStorage size: 1 initial: 0",
        "r allocateDuring: [ [ Array new: 2 ] on: exception do: [ :e | t at: 1 put: e class name ] ]. t at: 1",
        "#RegionSealed",
    ),
    Row(
        "SystemDictionary",
        "k",
        "k := 3",
        "Smalltalk at: #Fresh put: k",
        "3",
    ),
    Row(
        "TransactionBoundaryError",
        "k",
        "k := Error",
        "[ Transaction atomic: [ k signal: 'x' ] ] on: exception do: [ :e | e resume: 3 ]",
        "TransactionBoundaryError: ",
    ),
    Row(
        "TransactionEffectError",
        "k",
        "k := OwnedRegion",
        "Transaction atomic: [ k create ]",
        "TransactionEffectError: ",
    ),
    Row(
        "TransferAbandoned",
        "t",
        "t := TransferReceiver new. t abandon",
        "t claim",
        "TransferAbandoned: ",
    ),
    Row(
        "ValueClass",
        "k",
        "k := 3",
        "Smalltalk at: #Fresh put: k",
        "3",
    ),
    Row(
        "ValueObject",
        "k",
        "k := ValueObject",
        "k isAbstract",
        "true",
    ),
    Row(
        "Warning",
        "k",
        "k := Warning",
        "Transaction atomic: [ k new signal: 'w'. 5 ]",
        "5",
    ),
    // Ran without end once every exception was taken for a Warning.
    Row(
        "Warning",
        "k",
        "k := Object",
        "Transaction atomic: [ k new ]",
        "Error: ",
    ),
];

/// Names that Smalltalk code of the kernel meets, on the way of the row, before the runtime does.
const BY_SMALLTALK: [&str; 2] = ["AllocationDomain", "InvalidSchedule"];

/// The program of `row` around `change`, a change of the name.
fn program(row: &Row, change: &str) -> String {
    let Row(_, temporaries, before, asks, _) = row;
    format!(
        "| exception {temporaries} | exception := Exception. {before}. \
         [ {change} ] on: exception do: [ :e | e return: nil ]. \
         ^ [ [ {asks} ] value printString ] on: exception do: [ :e | \
         e return: e class name , ': ' , e messageText ]"
    )
}

#[test]
fn a_name_that_a_program_binds_or_removes_changes_nothing_in_the_runtime() {
    let Some(image) = kernel() else { return };
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some(row) = ROWS.get(next.fetch_add(1, Ordering::Relaxed)) {
            let Row(name, _, _, _, expected) = row;
            let as_it_is = run(image, &program(row, "nil"));
            assert!(as_it_is.contains(expected), "{name}: {as_it_is}");
            let removed = format!("Smalltalk removeKey: #{name}");
            assert_eq!(run(image, &program(row, &removed)), as_it_is, "{removed}");
            // The workers' interpreters have the table too.
            let workers = ["--parallel", "--workers", "4"];
            let answer = run_in(image, &workers, &program(row, &removed));
            assert_eq!(answer, as_it_is, "{removed}, on 4 workers");
            if !BY_SMALLTALK.contains(name) {
                let bound = format!("Smalltalk at: #{name} put: Object");
                assert_eq!(run(image, &program(row, &bound)), as_it_is, "{bound}");
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(work);
        }
    });
}

/// §28.3: a class that is changed in place, by a class variable, a comment and a method, is the same
/// class for the runtime.
#[test]
fn a_class_changed_in_place_is_still_the_runtimes() {
    let Some(image) = kernel() else { return };
    let answer = run(
        image,
        "| k t | k := InvalidPriority. t := Task execute: [ 1 ]. \
         k primUpdate: { #classVars -> #('var Mark'). #comment -> 'changed' }. \
         k addSelector: #mark withMethod: (Compiler compile: 'mark ^ 5' in: k classified: #checks). \
         ^ [ t priority: 99 ] on: k do: [ :e | e return: { e mark. e class comment } ]",
    );
    assert_eq!(answer, "#(5 'changed')");
}

/// A class of a program that has the name of one of the kernel's is a class like any other: the
/// runtime goes on with its own.
#[test]
fn a_programs_class_of_the_same_name_is_never_the_runtimes() {
    let Some(image) = kernel() else { return };
    let answer = run(
        image,
        "| k own t | k := InvalidPriority. t := Task execute: [ 1 ]. \
         Smalltalk removeKey: #InvalidPriority. \
         own := Behavior primDefine: { #name -> #InvalidPriority. #superclass -> #IdentityObject. \
         #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests'. #comment -> 'a programs own' }. \
         Smalltalk at: #InvalidPriority put: own. \
         ^ [ t priority: 99 ] on: Exception do: [ :e | e return: { \
         e class == k. e class == own. (Smalltalk at: #InvalidPriority) == own. own name } ]",
    );
    assert_eq!(answer, "#(true false true #InvalidPriority)");
}

/// The value branch and `isAbstract` ask for the kernel's class, not for a class of its name.
#[test]
fn a_class_is_no_root_by_its_name() {
    let Some(image) = kernel() else { return };
    let own = |name: &str| {
        run(
            image,
            &format!(
                "| own | Smalltalk removeKey: #{name}. own := Behavior primDefine: {{ #name -> #{name}. \
                 #superclass -> #Error. #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests'. \
                 #comment -> 'own' }}. \
                 own addSelector: #hash withMethod: (Compiler compile: 'hash ^ 7' in: own classified: nil). \
                 ^ {{ own name. own isAbstract. own new hash }}"
            ),
        )
    };
    for name in ["ValueObject", "IdentityObject"] {
        assert_eq!(own(name), format!("#(#{name} false 7)"));
    }
}

/// Builds the project `name`, whose load step runs `change`, and answers its image.
fn image_after(name: &str, change: &str) -> Option<PathBuf> {
    let kernel = corpus()?;
    let project = scratch().join(name);
    let sources = project.join("st/Load");
    std::fs::create_dir_all(&sources).unwrap();
    for (path, text) in [
        (
            project.join("project.st"),
            "Project { #name : 'Load', #sources : 'st' }".to_string(),
        ),
        (
            sources.join("package.st"),
            "\"What changes a name.\"\nPackage { #name : #Load, #temporaries : #classic, #requires : [ #'Kernel-Objects', #'Kernel-Exceptions', #'Kernel-Closures', #System ] }".to_string(),
        ),
        (
            sources.join("Changer.class.st"),
            format!(
                "\"Changes names of the kernel's.\"\nClass {{\n\t#name : #Changer,\n\t#superclass : #IdentityObject,\n\t#category : 'Load'\n}}\n\n{{ #category : #'class initialization' }}\nChanger class >> initialize [\n\t{change}\n]\n"
            ),
        ),
    ] {
        std::fs::write(path, text).unwrap();
    }
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let (built, out) = finish(&["build", "--project", p, "--kernel", k]);
    assert!(built, "{change}: {out}");
    Some(project.join("build/Load.mtimage"))
}

/// An image keeps what its names are bound to. An application may remove names of the kernel in its
/// load step, so that nobody changes its code any more (`PackageManager`), and its image opens and
/// runs, the compiler included.
#[test]
fn an_image_without_the_names_opens_and_runs() {
    let names = [
        "CapturePlan",
        "ExceptionEscapeSchema",
        "Float",
        "Interval",
        "InvalidPriority",
        "InvalidSchedule",
        "MethodModel",
        "Package",
        "PackageManager",
        "RegionDescriptor",
        "RegionSealed",
        "SystemDictionary",
        "TransferAbandoned",
        "ValueClass",
    ];
    let removals = names.map(|name| format!("Smalltalk removeKey: #{name}"));
    let Some(image) = image_after("without", &removals.join(". ")) else {
        return;
    };
    let gone = names.map(|name| format!("(Smalltalk at: #{name} ifAbsent: [ nil ]) isNil"));
    let asked = format!("{{ {} }} allSatisfy: [ :each | each ]", gone.join(". "));
    assert_eq!(run(&image, &asked), "true");
    let caught = |ask: &str| {
        format!("[ {ask} ] on: Error do: [ :e | e return: e class name , ': ' , e messageText ]")
    };
    for (ask, expected) in [
        ("1.5 + 1", "2.5"),
        ("Compiler evaluate: '2.5'", "2.5"),
        ("Smalltalk at: #Fresh put: 3", "3"),
        (
            "Transaction atomic: [ 1 / 0 ]",
            "'ZeroDivide: division by zero'",
        ),
        ("(Task execute: [ 1 ]) priority: 99", "'InvalidPriority: "),
        (
            "(OwnedRegion create allocateDuring: [ Array new: 2 ]) size",
            "2",
        ),
        (
            "[ :r | TransferUnit define: r. r registerSubregionContaining: { } ] value: OwnedRegion create",
            "'RegionSealed: ",
        ),
        (
            "Compiler evaluate: '| var n | n := 1. ([ n + 1 ] futureUnder: #(n)) value'",
            "2",
        ),
        // A classic temporary, by the policy that the record of the class's package has: the compiler
        // in Smalltalk and its twin in Rust.
        (
            "(Compiler compile: 'kept | n | [ n := 1 ] value. ^ n' in: Changer classified: nil) selector",
            "#kept",
        ),
        (
            "(Compiler primCompile: 'kept | n | [ n := 1 ] value. ^ n' in: Changer classified: nil) selector",
            "#kept",
        ),
    ] {
        let answer = run(&image, &caught(ask));
        assert!(answer.starts_with(expected), "{ask}: {answer}");
    }
}

/// The runtime and the compiler hold one class of a name, the kernel's, where a load step has put a
/// class of its own under it: the schema of a class defined at run time is the one with which an
/// exception leaves a transaction as itself.
#[test]
fn a_class_of_the_load_step_is_never_the_runtimes() {
    let own = |name: &str, superclass: &str, variables: &str| {
        format!(
            "Smalltalk removeKey: #{name}. Smalltalk at: #{name} put: (Behavior primDefine: \
             {{ #name -> #{name}. #superclass -> #{superclass}. {variables} \
             #category -> #Load. #package -> #Load. #comment -> 'own' }})"
        )
    };
    let slots = "#instVars -> #(#exceptionClass #tagName #version #delivery #fields #omissions \
         #causalLimit #resumption #summary).";
    let change = [
        own("ExceptionEscapeSchema", "IdentityObject", slots),
        own("RegionSealed", "Error", ""),
        own("CapturePlan", "IdentityObject", ""),
    ];
    let Some(image) = image_after("own", &change.join(". ")) else {
        return;
    };
    for (ask, expected) in [
        (
            "| k | k := Behavior primDefine: { #name -> #Fresh. #superclass -> #Error. \
             #escapeSchema -> { #tag -> #Fresh. #delivery -> #typed. #fields -> { #messageText -> #immutableText } }. \
             #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests'. #comment -> 'fresh' }. \
             ^ [ Transaction atomic: [ k signal: 'x' ] ] on: Exception do: [ :e | e return: e class name ]",
            "#Fresh",
        ),
        (
            "| r | r := OwnedRegion create. TransferUnit define: r. \
             ^ [ r allocateDuring: [ Array new: 2 ] ] on: Error do: [ :e | e return: (e class == RegionSealed or: [ e class name ]) ]",
            "#RegionSealed",
        ),
        (
            "Compiler evaluate: '| var n | n := 1. ([ n + 1 ] futureUnder: #(n)) value'",
            "2",
        ),
    ] {
        assert_eq!(run(&image, ask), expected, "{ask}");
    }
}

/// The compiler at run time takes the kernel's classes too, whatever their names are bound to: for
/// each kind of literal, for a method and its blocks, and for the schema and the facilities of a class
/// defined at run time. Smalltalk code of the kernel names most of these classes itself, so the names
/// are removed here and not bound to something else, but for those that it does not need on the way.
/// What a source text names stays a name: a brace array is a send to `Array`, and the generated
/// initializer of a `local`, `dynamic` or `once` binding names `ProcessLocal`, `DynamicBinding` or
/// `WriteOnce`.
#[test]
fn the_compiler_finds_the_kernels_classes_whatever_their_names_are_bound_to() {
    let Some(image) = kernel() else { return };
    let literals = [
        "#(1 #two)",
        "#[1 2]",
        "#abc",
        "''text''",
        "1.5",
        "100000000000000000000",
        "1.5s2",
        "$c",
        "[ :x | x + 1 ] value: 2",
        "| var n | n := 1. ([ n + 1 ] futureUnder: #(n)) value",
    ]
    .map(|source| format!("(k evaluate: '{source}')"))
    .join(". ");
    let class = "(Behavior primDefine: { #name -> #Fresh. #superclass -> #Error. \
         #classVars -> { { #Local. #local. '7' }. { #Dynamic. #dynamic. '8' }. { #Once. #once. '[ 9 ]' } }. \
         #escapeSchema -> { #tag -> #Fresh. #delivery -> #typed. #fields -> { #messageText -> #immutableText } }. \
         #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests'. #comment -> 'fresh' }) name";
    // The compiler written in Smalltalk, which hands the runtime a model of the method.
    let method = "(k compile: 'marked: x | var t | <marked: 3> t := [ :y | y + x ]. \
         ^ Association -> (t value: 3)' in: Association classified: nil) selector";
    let names = [
        "Array",
        "BindingReference",
        "BlockModel",
        "ByteArray",
        "CaptureManifest",
        "CapturePlan",
        "CompiledBlock",
        "CompiledMethod",
        "ExceptionEscapeSchema",
        "Float",
        "LargeInteger",
        "LiteralArray",
        "ManifestModel",
        "Metaclass",
        "MethodModel",
        "PragmaModel",
        "PrimitiveModel",
        "ScaledDecimal",
        "String",
        "Symbol",
        "TempDecl",
    ];
    let answer = |change: &str| {
        run(
            image,
            &format!(
                "| k change | k := Compiler. change := [ {change} ]. change value. \
                 ^ [ {{ {literals}. {method}. {class} }} printString ] on: Exception \
                 do: [ :e | e return: e class name , ': ' , e messageText ]"
            ),
        )
    };
    let as_it_is = answer("nil");
    assert!(as_it_is.contains("#marked: #Fresh)"), "{as_it_is}");
    for name in names {
        let removed = format!("Smalltalk removeKey: #{name}");
        assert_eq!(answer(&removed), as_it_is, "{removed}");
    }
    for name in ["CapturePlan", "ExceptionEscapeSchema", "CompiledBlock"] {
        let bound = format!("Smalltalk at: #{name} put: Object");
        assert_eq!(answer(&bound), as_it_is, "{bound}");
    }
}
