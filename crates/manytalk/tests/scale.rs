//! What work on a large project costs, counted in the interpreter's steps and never in time: the same is asked
//! of a small project and of one with four times the packages and classes, and what each package or class
//! more costs has a bound. A walk over all of them, where an index has the answer, or a list that is looked
//! through for each of its elements goes far past it. With 20,000 classes such a list kept a question waiting
//! for minutes.

mod common;

use std::path::Path;

/// A project of `packages` packages of ten classes each, all of which have the same three selectors, and of a
/// class with a method in a protocol of its own for each package.
fn project(dir: &Path, packages: usize) {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("project.st"), "Project { #name : 'Big' }").unwrap();
    for package in 0..packages {
        let name = format!("Big-P{package}");
        let folder = dir.join("src").join(&name);
        std::fs::create_dir(&folder).unwrap();
        let record = format!("Package {{ #name : #'{name}' }}\n");
        std::fs::write(folder.join("package.st"), record).unwrap();
        for number in 0..10 {
            let class = format!("BigP{package}C{number}");
            let mut text = format!(
                "\"Generated.\"\nClass {{ #name : #{class}, #superclass : #IdentityObject, #category : #'{name}' }}\n"
            );
            for method in 0..3 {
                text.push_str(&format!(
                    "\n{{ #category : #values }}\n{class} >> value{method} [\n\t^ {method}\n]\n"
                ));
            }
            std::fs::write(folder.join(format!("{class}.class.st")), text).unwrap();
        }
    }
    let mut wide = String::from(
        "\"Generated.\"\nClass { #name : #BigWide, #superclass : #IdentityObject, #category : #'Big-P0' }\n",
    );
    for method in 0..packages {
        wide.push_str(&format!(
            "\n{{ #category : #p{method} }}\nBigWide >> wide{method} [\n\t^ {method}\n]\n"
        ));
    }
    std::fs::write(dir.join("src/Big-P0/BigWide.class.st"), wide).unwrap();
}

/// The steps that each of these takes in the project in `dir`: the index of selectors, the check of a class's
/// files before a save, the files of a saved method that its file has, the packages' names asked for a second time, the
/// application's names after one package more, which each change asks for, the list of packages, the export
/// of one package, the protocols of a class, and the files of a saved method that its file has not got, where no
/// host names the files of its class.
fn steps_in(dir: &Path) -> [i64; 9] {
    const ASK: &str = "| steps used writer files saving manager session |
steps := [ (RuntimeDiagnostics processes detect: [ :each | (each at: 4) == #running ]) at: 6 ].
used := [ :block | | before | before := steps value. block value. steps value - before ].
writer := SourcesWriter on: '/nowhere' files: SystemFile applicationPackages: ((PackageManager packageNames select: [ :each | each beginsWith: 'Big' ]) asArray).
files := RecordingFiles new.
files at: '/sources/Big-P0/BigP0C0.class.st' put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: #BigP0C0)).
saving := SourcesWriter on: '/sources' files: files applicationPackages: ((PackageManager packageNames select: [ :each | each beginsWith: 'Big' ]) asArray).
manager := PackageManager basicNew.
manager initialize; packageNames.
PackageManager apply: (PackageDefinition name: #'Big-More' requires: #() comment: 'c').
writer noteApplicationPackage: 'Big-More'.
session := ToolSession on: nil.
session sourcesWriter: writer.
{ used value: [ manager buildIndex ].
  used value: [ writer refusalForTargets: { { #class. 'BigP0C0' } } ].
  used value: [ saving syncMethod: #value1 side: #instance className: 'BigP0C0' categories: #() ].
  used value: [ manager packageNames ].
  used value: [ writer applicationPackages ].
  used value: [ session packages ].
  used value: [ (ToolSession on: RecordingConnection new) export: (Dictionary new at: 'package' put: 'Big-P1'; yourself) id: 1 ].
  used value: [ (ToolSession on: RecordingConnection new) protocols: (Dictionary new at: 'class' put: 'BigWide'; yourself) id: 1 ].
  used value: [ writer syncMethod: #value1 side: #instance className: 'BigP0C0' categories: #() ] }";
    let output = common::manytalk_command()
        .args(["run", "--project"])
        .arg(dir)
        .arg("--kernel")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus"))
        .args(["--eval", ASK])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let numbers: Vec<i64> = (text.trim().trim_start_matches("#(").trim_end_matches(')'))
        .split_whitespace()
        .map_while(|word| word.parse().ok())
        .collect();
    numbers
        .try_into()
        .unwrap_or_else(|_| panic!("{text}{}", String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn what_a_save_costs_does_not_grow_with_the_square_of_the_project() {
    let dir = mt_scratch::path("manytalk-scale");
    let _ = std::fs::remove_dir_all(&dir);
    let (small, large) = (dir.join("small"), dir.join("large"));
    project(&small, 30);
    project(&large, 120);
    let (small, large) = (steps_in(&small), steps_in(&large));
    let _ = std::fs::remove_dir_all(&dir);
    let more = |index: usize, count: i64| (large[index] - small[index]) / count;
    // 1,600 steps a class; 80,000 with a copy of the selector's list for each class that has it.
    let index = more(0, 900);
    assert!(
        index < 5_000,
        "the index: {index} steps for each class more"
    );
    // 1,100 steps a package, for two paths; 27,000 with a list looked through for each path.
    let check = more(1, 90);
    assert!(
        check < 2_000,
        "the check of a class's files: {check} steps for each package more"
    );
    let files = more(2, 90);
    assert!(
        files < 1_000,
        "a method's files: {files} steps for each package more"
    );
    assert!(
        large[3] < 1_000,
        "the names, sorted already: {} steps",
        large[3]
    );
    // 110 steps a package; 1,300 with the names looked through for each of them, and the more the more there are.
    let names = more(4, 90);
    assert!(
        names < 300,
        "the application's packages: {names} steps for each package more"
    );
    // 4,100 steps a package; 6,600 with the names looked through for each row.
    let list = more(5, 90);
    assert!(
        list < 5_000,
        "the list of packages: {list} steps for each package more"
    );
    // Nothing; 6,900 steps with a walk over all classes for the methods that the package adds to others.
    let export = more(6, 900);
    assert!(
        export < 100,
        "the export of a package: {export} steps for each class of another one more"
    );
    // 7,000 steps a method, each in a protocol of its own; 35,000 with a walk over all methods for each protocol.
    let protocols = more(7, 90);
    assert!(
        protocols < 12_000,
        "a class's protocols: {protocols} steps for each method more"
    );
    // 4,100 steps a package: two files are looked for in each folder. A host has their names in memory, and then
    // nothing is looked for (SourcesWriterWaysTest >> testTheWriterLooksOnlyWhereItHasTo).
    let look = more(8, 90);
    assert!(
        look < 5_000,
        "the look for a method in other files: {look} steps for each package more"
    );
}
