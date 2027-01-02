//! What the index of selectors costs in a large project, counted in the interpreter's steps and never in time: it is
//! built in a small project and in one with four times the packages and classes, and what each class more costs has a
//! bound. With 20,000 classes that all have a selector, a list that was copied for each of them took minutes.

mod common;

use std::path::Path;

/// A project of `packages` packages of ten classes each, all of which have the same three selectors.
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
}

/// The steps that the index of selectors takes in the project in `dir`.
fn steps_in(dir: &Path) -> i64 {
    const ASK: &str = "| steps manager before |
steps := [ (RuntimeDiagnostics processes detect: [ :each | (each at: 4) == #running ]) at: 6 ].
manager := PackageManager basicNew.
manager initialize.
before := steps value.
manager buildIndex.
steps value - before";
    let output = common::manytalk_command()
        .args(["run", "--project"])
        .arg(dir)
        .arg("--kernel")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus"))
        .args(["--eval", ASK])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    (text.trim().parse())
        .unwrap_or_else(|_| panic!("{text}{}", String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn the_index_of_selectors_does_not_grow_with_the_square_of_the_project() {
    let dir = std::env::temp_dir().join(format!("manytalk-scale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (small, large) = (dir.join("small"), dir.join("large"));
    project(&small, 30);
    project(&large, 120);
    let more = (steps_in(&large) - steps_in(&small)) / 900;
    let _ = std::fs::remove_dir_all(&dir);
    // 1,600 steps a class; 80,000 with a copy of the selector's list for each class that has it.
    assert!(more < 5_000, "{more} steps for each class more");
}
