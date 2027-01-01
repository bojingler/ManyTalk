//! Application projects on the built binary (ADR-035 B; the administrator's decision D119; slice
//! WS-AP1), over scratch copies of the example project `examples/shapes` and of small projects
//! written here: `build --project` and the build over several roots (the kernel's corpus first,
//! the application's sources root after it, a package name two roots define refused), the image
//! written atomically to `<project>/build/<name>.mtimage`, the load step after the boot (B.7: the
//! application's methods installed, its `local` binding's facility built, its class-side
//! `initialize` run in an ordinary process — a fresh identity object stored into a class-side
//! binding refused as ADR-011 E.3 refuses a run-time class's — and its class sides sealed),
//! `verify --project` over both roots and its mismatch once an application file changes, `test
//! --project` running the application's tests alone, `run --project`, `lint --project` reporting
//! the application's findings alone, the load step announcing nothing while the primitives' own
//! selectors announce in the running image (ADR-035 K.9, slice WS-MV1), the binary Cargo built
//! finding the checkout's corpus with no `--kernel` (B.2's note, slice WS-CC3), `run --project`
//! processes started together with build directories of their own and without the step limit
//! (ADR-T01 F row H12, TESSERA's decision T28), the usage rules of `--project`, `--kernel`
//! and `--build-dir`, generated applications at size: 4 000 classes built and the boot's
//! steps a class bounded (the size audit's F22 and F23, slice WS-K94), and the refusal of an image
//! with a TESSERA home in it (ADR-T01 D.6), and the folder that `manytalk new` makes. The
//! browser's write-back under `serve --project` is `serve.rs`'s. Standard library only (ADR-007).

mod common;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

fn manytalk() -> Command {
    common::manytalk_command()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The kernel's corpus, `None` (the test skipped) without one.
fn kernel() -> Option<PathBuf> {
    let corpus = repo_root().join("corpus");
    if corpus.is_dir() {
        Some(corpus.canonicalize().unwrap())
    } else {
        println!("skipped: no corpus directory");
        None
    }
}

/// A fresh scratch directory for `name`.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manytalk-project-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            if entry.file_name() != "build" {
                copy_tree(&entry.path(), &target);
            }
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// A scratch copy of `examples/shapes`.
fn shapes(name: &str) -> PathBuf {
    let dir = scratch(name).join("shapes");
    copy_tree(&repo_root().join("examples/shapes"), &dir);
    dir
}

/// `manytalk <args>` run to its end.
fn run(args: &[&str]) -> Output {
    manytalk()
        .args(args)
        .output()
        .expect("the manytalk binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Writes `files` (relative path, text) under `dir`.
fn write(dir: &Path, files: &[(&str, &str)]) {
    for (path, contents) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
}

/// `manytalk new` makes a project that every command takes untouched: it builds with both packages, `lint`
/// finds nothing, and `test` says 0 tests without an error, where a filter that keeps no test stays one.
/// `run` evaluates the expression that the new `project.st` has.
/// The path has a space and an umlaut in it, and the three commands it prints name the program as it was
/// started. A second run writes nothing.
#[test]
fn a_new_projects_folder_is_opened_and_tested_untouched() {
    let Some(kernel) = kernel() else { return };
    let dir = scratch("new").join("Eigene Übungen");
    std::fs::create_dir(&dir).unwrap();
    let project = dir.join("bank");
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());

    let made = run(&["new", p]);
    assert!(made.status.success(), "{}", text(&made.stderr));
    let out = text(&made.stdout);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert_eq!(
        lines[0],
        format!("Made {p}: the project Bank, with the packages Bank and Bank-Tests.")
    );
    for (line, words) in [
        (lines[1], "serve --project "),
        (lines[2], "run --project "),
        (lines[3], "test --project "),
    ] {
        assert!(line.contains("manytalk") && line.contains(words), "{line}");
        assert!(
            line.contains(&format!("'{p}'")) || line.contains(&format!("\"{p}\"")),
            "{line}"
        );
    }
    assert_eq!(entries(&project), [".gitignore", "project.st", "src"]);

    let linted = run(&["lint", "--project", p, "--kernel", k]);
    assert!(linted.status.success(), "{}", text(&linted.stdout));
    let tested = run(&["test", "--project", p, "--kernel", k]);
    let said = text(&tested.stdout);
    assert!(tested.status.success(), "{said}{}", text(&tested.stderr));
    assert!(
        said.starts_with("0 tests: 0 passed, 0 failed, 0 errors"),
        "{said}"
    );
    assert!(text(&tested.stderr).contains("the project has no test yet"));
    let ran = run(&["run", "--project", p, "--kernel", k]);
    assert_eq!((ran.status.code(), &*text(&ran.stdout)), (Some(0), "7\n"));
    let filtered = run(&["test", "--project", p, "--kernel", k, "--filter", "Bank"]);
    assert_eq!(filtered.status.code(), Some(1));
    assert!(text(&filtered.stderr).contains("no test matches"));
    let packages = "PackageManager packageNames select: [ :each | each beginsWith: 'Bank' ]";
    let asked = run(&["run", "--project", p, "--kernel", k, "--eval", packages]);
    let packages = text(&asked.stdout);
    assert!(
        packages.contains("#Bank #'Bank-Tests'"),
        "{packages}{}",
        text(&asked.stderr)
    );

    let again = run(&["new", p]);
    assert_eq!(again.status.code(), Some(1));
    assert!(
        text(&again.stderr).contains("nothing was made"),
        "{}",
        text(&again.stderr)
    );
    for (args, status, words) in [
        (vec!["new"], 2, "`manytalk new bank`"),
        (vec!["new", "my", "bank"], 2, "in quotes"),
        (
            vec!["--seed", "3", "new", "x"],
            2,
            "`--seed` is not a new option",
        ),
    ] {
        let refused = manytalk().args(&args).current_dir(&dir).output().unwrap();
        let said = text(&refused.stderr);
        assert_eq!(refused.status.code(), Some(status), "{args:?}: {said}");
        assert!(said.contains(words), "{args:?}: {said}");
    }
    // Which names are the kernel's says the corpus that the program finds, here the working directory's.
    let taken = dir.join("system");
    let refused = manytalk()
        .args(["new", taken.to_str().unwrap()])
        .current_dir(kernel.parent().unwrap())
        .output()
        .unwrap();
    let said = text(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(
        said.contains("ManyTalk has a package `System` itself"),
        "{said}"
    );
    assert_eq!(entries(&dir), ["bank"]);
}

/// The report of an error runs no method, so it has the class alone of an exception whose class makes its
/// text itself. `run` and `test` ask it once its process has ended, for a second at most: a `description`
/// that fails, or doesn't end, leaves the report as it is.
#[test]
fn an_exception_whose_class_makes_its_text_is_reported_with_it() {
    let Some(kernel) = kernel() else { return };
    let dir = scratch("own-text");
    let failure = |name: &str, body: &str| {
        format!(
            "\"A failure.\"\nClass {{ #name : #{name}, #superclass : #Error, #category : 'Bank' }}\n\n\
             {{ #category : #accessing }}\n{name} >> description [\n\t{body}\n]\n"
        )
    };
    write(
        &dir,
        &[
            ("project.st", "Project { #name : 'Bank', #sources : 'src' }"),
            (
                "src/Bank/package.st",
                "\"The bank.\"\nPackage { #name : #Bank, #requires : [ #'Kernel-Objects', #SUnit ] }",
            ),
            (
                "src/Bank/NotEnough.class.st",
                &failure("NotEnough", "^ 'not enough ', 'money'"),
            ),
            ("src/Bank/Broken.class.st", &failure("Broken", "^ self foo")),
            (
                "src/Bank/Endless.class.st",
                &failure("Endless", "[ true ] whileTrue: [ Processor yield ]"),
            ),
            (
                "src/Bank/BankTest.class.st",
                "\"The test.\"\nClass { #name : #BankTest, #superclass : #TestCase, #category : 'Bank' }\n\n\
                 { #category : #tests }\nBankTest >> testPay [\n\tNotEnough signal\n]\n",
            ),
        ],
    );
    let (p, k) = (dir.to_str().unwrap(), kernel.to_str().unwrap());
    let eval = |source: &str, more: &[&str]| {
        let mut args = vec!["run", "--project", p, "--kernel", k, "--eval", source];
        args.extend(more);
        let output = run(&args);
        assert_eq!(output.status.code(), Some(1));
        let said = text(&output.stderr);
        said.lines().skip(1).map(str::to_string).collect::<Vec<_>>()
    };
    for more in [&["--reference"][..], &["--parallel"][..]] {
        let said = eval("NotEnough signal", more);
        assert_eq!(said.first().unwrap(), "Unhandled NotEnough", "{said:?}");
        assert_eq!(
            said.last().unwrap(),
            "Unhandled NotEnough: not enough money",
            "{said:?}"
        );
        for class in ["Broken", "Endless"] {
            let said = eval(&format!("{class} signal"), more);
            assert_eq!(
                said.first().unwrap(),
                &format!("Unhandled {class}"),
                "{said:?}"
            );
            assert!(said.last().unwrap().starts_with("  "), "{said:?}");
        }
    }
    let tested = run(&["test", "--project", p, "--kernel", k]);
    let said = text(&tested.stdout);
    assert!(
        said.contains("testPay ... ERROR: [seed 1] Unhandled NotEnough: not enough money\n"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// D273: `#run` of `project.st` is what `run --project` evaluates, and what the image that `build` makes
/// runs by itself, as `--eval` would: its output, its answer, its exit status. `--eval` wins over it.
/// `inspect` shows it, and `verify` compares it, for the corpus hash doesn't cover `project.st`. A project
/// without it is refused before anything is built, with the line to write.
#[test]
fn a_project_says_in_its_file_what_it_runs() {
    let Some(kernel) = kernel() else { return };
    let dir = scratch("runs");
    let bank = "Class {\n\t#name : #Account,\n\t#superclass : #IdentityObject,\n\t#category : 'Bank'\n}\n\n\
                { #category : #demo }\nAccount class >> demo [\n\tTranscript show: 'demo runs'; cr.\n\t^ 7\n]\n";
    let file = |run: &str| format!("Project {{\n\t#name : 'Bank'{run}\n}}\n");
    write(
        &dir,
        &[
            ("src/Bank/package.st", "Package { #name : #Bank }\n"),
            ("src/Bank/Account.class.st", bank),
            ("project.st", &file("")),
        ],
    );
    let (p, k) = (dir.to_str().unwrap(), kernel.to_str().unwrap());
    let over = |command: &str, more: &[&str]| {
        run(&[&[command, "--project", p, "--kernel", k], more].concat())
    };
    let said = |output: &Output| {
        (
            output.status.code(),
            text(&output.stdout),
            text(&output.stderr),
        )
    };
    let image = dir.join("build/Bank.mtimage");
    let bank = image.to_str().unwrap();

    let (code, out, err) = said(&over("run", &[]));
    assert_eq!((code, &*out), (Some(2), ""), "{err}");
    let shown = "Project {\n\t#name : 'Bank',\n\t#run : 'Account demo'\n}\n";
    assert!(err.contains("project.st doesn't say what to run"), "{err}");
    assert!(err.contains(shown), "{err}");
    assert!(err.contains("--eval 'Account demo'"), "{err}");
    assert!(!image.exists(), "nothing is built for it");

    // What was shown, copied.
    write(&dir, &[("project.st", shown)]);
    let answer = (Some(0), "demo runs\n7\n");
    for more in [&[][..], &["--reference"]] {
        let (code, out, err) = said(&over("run", more));
        assert_eq!((code, &*out), answer, "{err}");
    }
    let (code, out, _) = said(&over("run", &["--eval", "3 + 5"]));
    assert_eq!((code, &*out), (Some(0), "8\n"));
    for args in [&["run", bank][..], &["run", "--image", bank]] {
        let (code, out, err) = said(&run(args));
        assert_eq!((code, &*out, &*err), (answer.0, answer.1, ""));
    }
    let (_, out, _) = said(&run(&["inspect", bank]));
    assert!(out.contains("entry point:      Account demo\n"), "{out}");
    let (code, out, _) = said(&over("verify", &[]));
    assert_eq!(code, Some(0), "{out}");

    // An error ends it as it ends an expression of `--eval`.
    write(
        &dir,
        &[("project.st", &file(",\n\t#run : 'Account new foo'"))],
    );
    let (code, out, _) = said(&over("verify", &[]));
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("mismatch: the entry point: image Account demo, ")
            && out.contains("project.st Account new foo\n"),
        "{out}"
    );
    let of_file = said(&over("run", &[]));
    let of_option = said(&over("run", &["--eval", "Account new foo"]));
    assert_eq!(of_file, of_option);
    assert_eq!(of_file.0, Some(1));
    assert!(
        of_file
            .2
            .contains("Unhandled MessageNotUnderstood: Message not understood: foo"),
        "{}",
        of_file.2
    );

    // An image without sources has it too, and the kernel's has none.
    let (code, _, err) = said(&over("build", &["--no-sources"]));
    assert_eq!(code, Some(0), "{err}");
    let (_, out, _) = said(&run(&["inspect", bank]));
    assert!(out.contains("entry point:      one without"), "{out}");
    assert_eq!(said(&over("verify", &[])).0, Some(0));
    assert_eq!(said(&run(&["run", bank])).0, Some(1));
}

/// A `#run` that cannot run, here for a class that is gone, is said with its place in `project.st`: `build`
/// and `run` without `--eval` refuse the project, `lint` has it among its findings, and the commands that
/// may be where somebody repairs it warn and go on. So is a key that no project has.
#[test]
fn a_projects_expression_that_cannot_run_is_said_early() {
    let Some(kernel) = kernel() else { return };
    let dir = scratch("runs-not");
    let made = dir.join("bank");
    let (p, k) = (made.to_str().unwrap(), kernel.to_str().unwrap());
    assert!(run(&["new", p]).status.success());
    let project = made.join("project.st");
    let wrong = std::fs::read_to_string(&project)
        .unwrap()
        .replace("3 + 4", "Acount demo")
        .replace("#sources", "#source");
    std::fs::write(&project, wrong).unwrap();
    let place = "project.st:5:10: #run: undeclared variable Acount";
    for (command, more, status, warned) in [
        ("build", &[][..], 1, false),
        ("run", &[], 1, false),
        ("lint", &[], 1, false),
        ("run", &["--eval", "3 + 4"], 0, true),
        ("test", &[], 0, true),
    ] {
        let done = run(&[&[command, "--project", p, "--kernel", k], more].concat());
        let (out, err) = (text(&done.stdout), text(&done.stderr));
        let all = format!("{command} {more:?}:\n{out}\n{err}");
        assert_eq!(done.status.code(), Some(status), "{all}");
        let line = (all.lines())
            .find(|line| line.contains(place))
            .unwrap_or_else(|| panic!("{all}"));
        assert_eq!(line.starts_with("warning: "), warned, "{all}");
        assert!(
            err.contains("the key #source is unknown and passed over: did you mean #sources?"),
            "{all}"
        );
        // What was refused wrote no image.
        if command == "build" {
            assert!(!made.join("build/Bank.mtimage").exists());
        }
    }

    // A value that is no expression is no more than that: the same commands go on. Every place is one in the
    // file, in the middle of a message and in a warning of the compiler too.
    let with = |run: &str| {
        let text = format!("Project {{\n\t#name : 'Bank',\n\t#run : {run}\n}}\n");
        std::fs::write(&project, text).unwrap();
    };
    let over = |command: &str, more: &[&str]| {
        let done = run(&[&[command, "--project", p, "--kernel", k], more].concat());
        (done.status.code(), text(&done.stderr))
    };
    for (value, said) in [
        ("''", "project.st:3:9: #run is empty"),
        ("3", "project.st:3:9: #run must be a string"),
        ("#demo", "project.st:3:9: #run must be a string"),
        (
            "'3 foo: [ 4'",
            "project.st:3:20: #run: ']' expected to close block opened at line 3, column 17",
        ),
    ] {
        with(value);
        for (command, more, status) in [
            ("run", &[][..], 1),
            ("run", &["--eval", "3 + 4"], 0),
            ("test", &[], 0),
        ] {
            let (code, err) = over(command, more);
            assert_eq!(code, Some(status), "{command} {more:?} of {value}: {err}");
            assert!(err.contains(said), "{command} {more:?} of {value}: {err}");
        }
    }
    with("'| var n | n := 0. [ n := n + 1 ] future value'");
    let (_, err) = over("run", &[]);
    assert!(
        err.contains("warning: ")
            && err.contains("project.st:3:28: #run: the block of #future captures"),
        "{err}"
    );
}

/// ADR-035 B.2, B.3, B.7: the example project builds from both roots into
/// `build/Shapes.mtimage`, the report naming the roots, the application's packages and the load
/// step; `verify --project` proves both roots and fails once an application file changes; `test
/// --project` runs the application's four tests alone; `run --project` answers from the image
/// the load step completed — the extension of a kernel class installed, the catalog initialised
/// and sealed, its local unit a facility —; `lint --project` checks the application's methods
/// alone. No temporary file of the atomic write is left behind.
#[test]
fn the_example_project_builds_verifies_tests_and_runs() {
    let Some(kernel) = kernel() else { return };
    let project = shapes("example");
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let built = run(&["build", "--project", p, "--kernel", k]);
    let out = text(&built.stdout);
    assert!(built.status.success(), "{out}{}", text(&built.stderr));
    let image = project.join("build/Shapes.mtimage");
    assert!(image.is_file());
    assert!(
        out.contains("project Shapes:")
            && out.contains("application packages: Shapes, Shapes-Tests"),
        "{out}"
    );
    assert!(
        // Departure 1 pinned (the review's m1): every method of the application was found absent
        // from the image after the boot, before the load step installed it.
        out.contains("boot: Smalltalk bootstrapExcept: done")
            && out.contains(
                "load: 22 methods of the application installed after the boot (22 checked absent before), 1 facilities bound"
            )
            && out.contains("(ShapeCatalog)"),
        "{out}"
    );
    let leftovers: Vec<_> = std::fs::read_dir(project.join("build"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        leftovers,
        ["Shapes.mtimage"],
        "the atomic write left {leftovers:?}"
    );

    let verified = run(&["verify", "--project", p, "--kernel", k]);
    let out = text(&verified.stdout);
    assert!(verified.status.success(), "{out}{}", text(&verified.stderr));
    assert!(out.contains("ok: ") && out.contains(" and "), "{out}");
    // The same check with the roots and the image named.
    let src = project.join("src");
    let named = run(&["verify", k, src.to_str().unwrap(), image.to_str().unwrap()]);
    assert!(named.status.success(), "{}", text(&named.stdout));
    // The kernel's root alone is another corpus: its hash is the kernel image's, not this one.
    let kernel_only = run(&["verify", k, image.to_str().unwrap()]);
    assert_eq!(kernel_only.status.code(), Some(1));
    assert!(text(&kernel_only.stdout).contains("mismatch: the corpus sources differ"));

    let tested = run(&["test", "--project", p, "--kernel", k]);
    let out = text(&tested.stdout);
    assert!(tested.status.success(), "{out}{}", text(&tested.stderr));
    assert!(
        out.contains("4 tests: 4 passed, 0 failed, 0 errors, 0 skipped"),
        "{out}"
    );
    assert!(
        out.lines()
            .filter(|l| l.contains(" ... "))
            .all(|l| l.starts_with("Shapes-Tests.ShapesTest>>")),
        "{out}"
    );
    assert!(text(&tested.stderr).contains("manytalk test: built "));

    let ran = run(&[
        "run",
        "--project",
        p,
        "--kernel",
        k,
        "--eval",
        "{ 9 isSquare. ShapeCatalog kinds. (Square side: 4) area. RuntimeDiagnostics isSealed: ShapeCatalog. ShapeCatalog unit }",
    ]);
    assert!(ran.status.success(), "{}", text(&ran.stderr));
    assert_eq!(
        text(&ran.stdout).trim_end(),
        "#(true #(#Square #Rect) 16 true 1)"
    );

    let linted = run(&["lint", "--project", p, "--kernel", k]);
    let out = text(&linted.stdout);
    assert!(linted.status.success(), "{out}{}", text(&linted.stderr));
    assert!(out.starts_with("22 methods checked: 0 redundant"), "{out}");

    // An edit of an application file is a mismatch until the next build.
    let square = project.join("src/Shapes/Square.class.st");
    let edited = std::fs::read_to_string(&square)
        .unwrap()
        .replace("^ side * side", "^ side squared");
    std::fs::write(&square, edited).unwrap();
    let stale = run(&["verify", "--project", p, "--kernel", k]);
    assert_eq!(stale.status.code(), Some(1), "{}", text(&stale.stdout));
    assert!(text(&stale.stdout).contains("mismatch: the corpus sources differ"));
    assert!(
        run(&["build", "--project", p, "--kernel", k])
            .status
            .success()
    );
    assert!(
        run(&["verify", "--project", p, "--kernel", k])
            .status
            .success()
    );
    let _ = std::fs::remove_dir_all(project.parent().unwrap());
}

/// Slice WS-CC3 (ADR-035 B.2's note): the binary Cargo built, `<checkout>/target/<profile>/
/// manytalk`, finds the checkout's `corpus/` with no `--kernel`, from a working directory with no
/// `corpus/` — and the build's message says which corpus it took. Skipped when Cargo builds
/// elsewhere (`CARGO_TARGET_DIR`), where the rule finds nothing on purpose.
#[test]
fn a_checkouts_binary_finds_the_checkouts_corpus() {
    let Some(kernel) = kernel() else { return };
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_manytalk"))
        .canonicalize()
        .unwrap();
    let target = exe.parent().and_then(Path::parent);
    if target.and_then(Path::file_name) != Some("target".as_ref())
        || target.and_then(Path::parent) != kernel.parent()
    {
        // Cargo built elsewhere (`CARGO_TARGET_DIR`): the rule finds nothing there on purpose.
        eprintln!(
            "skipped: the binary {} is not in {}'s target/<profile>/, where the checkout rule looks",
            exe.display(),
            kernel.parent().unwrap().display()
        );
        return;
    }
    let project = shapes("checkout");
    let elsewhere = project.parent().unwrap();
    assert!(!elsewhere.join("corpus").exists());
    let ran = manytalk()
        .args([
            "run",
            "--project",
            project.to_str().unwrap(),
            "--eval",
            "3 + 4",
        ])
        .current_dir(elsewhere)
        .output()
        .expect("the manytalk binary runs");
    let err = text(&ran.stderr);
    assert!(ran.status.success(), "{err}");
    assert_eq!(text(&ran.stdout).trim_end(), "7");
    assert!(
        err.contains(&format!(
            "from the kernel's corpus {} (the cargo checkout's that built this binary) and",
            kernel.display()
        )),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(elsewhere);
}

/// ADR-035 B.3: the kernel's corpus is the root that defines `Object`, wherever it stands: every order of
/// the kernel's root and two applications' gives the same image, booted or not, `verify` agrees in every
/// order, and an application that overrides a kernel method is told so.
#[test]
fn the_order_of_the_roots_does_not_matter() {
    let Some(kernel) = kernel() else { return };
    let dir = scratch("order");
    write(
        &dir,
        &[
            (
                "one/One/package.st",
                "\"The first application.\"\nPackage { #name : #One, #requires : [ #'Kernel-Objects', #'Kernel-Numbers' ] }",
            ),
            (
                "one/One/First.class.st",
                "\"Initialised in the load step.\"\nClass {\n\t#name : #First,\n\t#superclass : #IdentityObject,\n\t#classVars : [ 'Seven' ],\n\t#category : 'One'\n}\n\n{ #category : #'class initialization' }\nFirst class >> initialize [\n\tSeven := 7\n]\n\n{ #category : #answering }\nFirst class >> seven [\n\t^ Seven\n]\n",
            ),
            (
                "two/Two/package.st",
                "\"The second, which needs the first.\"\nPackage { #name : #Two, #requires : [ #One ] }",
            ),
            (
                "two/Two/Second.class.st",
                "\"Below the first.\"\nClass {\n\t#name : #Second,\n\t#superclass : #First,\n\t#category : 'Two'\n}\n",
            ),
            (
                "bad/Bad/package.st",
                "\"Overrides.\"\nPackage { #name : #Bad, #requires : [ #'Kernel-Numbers' ] }",
            ),
            (
                "bad/Bad/SmallInteger.extension.st",
                "Extension { #name : #SmallInteger }\n\n{ #category : #'*Bad' }\nSmallInteger >> squared [\n\t^ 0\n]\n",
            ),
        ],
    );
    let path = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let (k, one, two) = (kernel.to_str().unwrap(), path("one"), path("two"));
    let (one, two) = (one.as_str(), two.as_str());
    let orders = [[k, one, two], [one, k, two], [one, two, k]];
    for boot in [&[][..], &["--no-boot"]] {
        let mut images = Vec::new();
        for (number, order) in orders.iter().enumerate() {
            let image = path(&format!("{number}.mtimage"));
            let built = run(&[&["build"][..], order, &["-o", &image], boot].concat());
            let err = text(&built.stderr);
            assert!(built.status.success(), "{order:?} {boot:?}: {err}");
            images.push(image);
        }
        let bytes = |image: &String| std::fs::read(image).unwrap();
        assert!(images.iter().all(|i| bytes(i) == bytes(&images[0])));
        for order in orders {
            let verified = run(&[&["verify"][..], &order, &[&images[0]]].concat());
            assert!(verified.status.success(), "{}", text(&verified.stdout));
        }
        if boot.is_empty() {
            let ran = run(&["run", "--image", &images[2], "--eval", "Second seven"]);
            assert_eq!(text(&ran.stdout).trim_end(), "7", "{}", text(&ran.stderr));
        }
    }
    let (bad, image) = (path("bad"), path("bad.mtimage"));
    let refused = run(&["build", &bad, k, "-o", &image]);
    assert_eq!(refused.status.code(), Some(1));
    let err = text(&refused.stderr);
    assert!(
        err.contains("SmallInteger >> squared would override") && err.contains("no image written"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// ADR-035 B.2: `--kernel` names the kernel's corpus. Every command of a project refuses another
/// directory before it builds anything, and says what is missing.
#[test]
fn a_kernel_without_the_class_object_is_refused() {
    let project = shapes("no-kernel");
    let (p, src) = (project.to_str().unwrap(), project.join("src"));
    let (k, missing) = (
        src.to_str().unwrap(),
        "none of its packages defines the class Object",
    );
    for (command, rest) in [
        ("build", &[][..]),
        ("verify", &[]),
        ("test", &[]),
        ("run", &["--eval", "3"]),
        ("lint", &[]),
    ] {
        let refused = run(&[&[command, "--project", p, "--kernel", k][..], rest].concat());
        let err = text(&refused.stderr);
        assert!(
            !refused.status.success() && err.contains(missing),
            "{command}: {err}"
        );
    }
    assert!(!project.join("build").exists());
}

/// ADR-035 B.3: a package name the kernel's root and the application's both define is refused,
/// and so is a method two roots define — an override of a kernel method (question 4 of D119) —;
/// neither writes an image, and an image already there stays as it was.
#[test]
fn a_package_or_a_method_two_roots_define_is_refused() {
    let Some(kernel) = kernel() else { return };
    let project = scratch("clash");
    write(
        &project,
        &[
            ("project.st", "Project { #name : 'Clash' }"),
            (
                "src/Clash/package.st",
                "\"Overrides.\"\nPackage { #name : #Clash, #requires : [ #'Kernel-Numbers' ] }",
            ),
            (
                "src/Clash/Number.extension.st",
                "Extension { #name : #Number }\n\n{ #category : #'*Clash' }\nNumber >> squared [\n\t^ 0\n]\n",
            ),
        ],
    );
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    std::fs::create_dir_all(project.join("build")).unwrap();
    std::fs::write(project.join("build/Clash.mtimage"), b"the old image").unwrap();
    let refused = run(&["build", "--project", p, "--kernel", k]);
    assert_eq!(refused.status.code(), Some(1));
    let err = text(&refused.stderr);
    assert!(
        err.contains("Number >> squared is already defined in"),
        "{err}"
    );
    assert!(err.contains("no image written"), "{err}");
    assert_eq!(
        std::fs::read(project.join("build/Clash.mtimage")).unwrap(),
        b"the old image"
    );
    write(
        &project,
        &[(
            "src/Clash/package.st",
            "\"A kernel package's name.\"\nPackage { #name : #'Kernel-Numbers' }",
        )],
    );
    let refused = run(&["build", "--project", p, "--kernel", k]);
    assert_eq!(refused.status.code(), Some(1));
    let err = text(&refused.stderr);
    assert!(
        err.contains("package Kernel-Numbers is defined twice: in two sources roots"),
        "{err}"
    );
    // The integrator's rulings M1 and M2 on the review: a global the kernel binds is never
    // rebound — by a class or by a `#globals` entry —, and an extension of a kernel class whose
    // selector a kernel superclass defines is an override in effect, on either side.
    write(
        &project,
        &[
            (
                "src/Clash/package.st",
                "\"Rebinds.\"\nPackage { #name : #Clash, #requires : [ #'Kernel-Numbers' ], #globals : [ #Processor ] }",
            ),
            (
                "src/Clash/Integer.extension.st",
                "Extension { #name : #Integer }\n\n{ #category : #'*Clash' }\nInteger >> squared [\n\t^ 0\n]\n\n{ #category : #'*Clash' }\nInteger class >> new [\n\t^ 0\n]\n\n{ #category : #'*Clash' }\nInteger >> isClashProbe [\n\t^ true\n]\n",
            ),
            (
                "src/Clash/Transcript.class.st",
                "\"Named like a global.\"\nClass { #name : #Transcript, #superclass : #IdentityObject, #category : #Clash }\n",
            ),
        ],
    );
    // The override of a method Number defines itself was the plan's `already defined` above.
    std::fs::remove_file(project.join("src/Clash/Number.extension.st")).unwrap();
    let refused = run(&["build", "--project", p, "--kernel", k]);
    assert_eq!(refused.status.code(), Some(1));
    let err = text(&refused.stderr);
    for expected in [
        "the class Transcript of the application's package Clash names the global Transcript, the kernel's package System's #globals entry",
        "the #globals entry Processor of the application's package Clash names the global Processor",
        "Integer >> squared would override Number >> squared, a method of the kernel's package Kernel-Numbers",
        "Integer class >> new would override Number class >> new",
        "4 errors; no image written",
    ] {
        assert!(err.contains(expected), "{expected}: {err}");
    }
    assert!(!err.contains("isClashProbe"), "{err}");
    assert_eq!(
        std::fs::read(project.join("build/Clash.mtimage")).unwrap(),
        b"the old image"
    );
    let _ = std::fs::remove_dir_all(&project);
}

/// A method on a class of another package names the package in whose directory it stands. `build`, `test`,
/// `run` and `lint` say of every method that doesn't what to write, all at once, and make no image; with the
/// categories that they say the project builds, and the test that it adds to a class of the kernel's runs.
#[test]
fn an_extension_names_the_package_in_whose_directory_it_stands() {
    let Some(kernel) = kernel() else { return };
    let project = scratch("categories");
    let extension = |first: &str, second: &str| {
        format!(
            "Extension {{ #name : #Object }}\n\n{{ #category : {first} }}\nObject >> orderUp [\n\t^ 1\n]\n\n{{ #category : {second} }}\nObject >> orderDown [\n\t^ 2\n]\n"
        )
    };
    let path = "src/Shop-Core/Object.extension.st";
    write(
        &project,
        &[
            (
                "project.st",
                "Project { #name : 'Shop', #run : '3 orderUp' }",
            ),
            (
                "src/Shop-Core/package.st",
                "\"Orders.\"\nPackage { #name : #'Shop-Core', #requires : [ #'Kernel-Objects' ] }",
            ),
            (path, &extension("#'*Kernel-Objects-shop'", "#accessing")),
        ],
    );
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    for command in ["build", "run", "test", "lint"] {
        let refused = run(&[command, "--project", p, "--kernel", k]);
        assert_eq!(refused.status.code(), Some(1), "{command}");
        let err = text(&refused.stderr);
        for expected in [
            "Object.extension.st:4:1: Object >> orderUp: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `*Kernel-Objects-shop` names Kernel-Objects. Write { #category : #'*Shop-Core-shop' }",
            "Object.extension.st:9:1: Object >> orderDown: Shop-Core adds this method to a class of Kernel-Objects, so its category has to name Shop-Core, and `accessing` names none. Write { #category : #'*Shop-Core-accessing' }",
        ] {
            assert!(err.contains(expected), "{command}: {expected}: {err}");
        }
    }
    assert!(!project.join("build/Shop.mtimage").exists());
    let right = extension("#'*Shop-Core-shop'", "#'*Shop-Core-accessing'");
    write(&project, &[(path, &right)]);
    let ran = run(&["run", "--project", p, "--kernel", k]);
    assert_eq!(ran.status.code(), Some(0), "{}", text(&ran.stderr));
    assert!(text(&ran.stdout).contains('1'), "{}", text(&ran.stdout));
    let _ = std::fs::remove_dir_all(&project);
}

/// What the tools save goes into the folder of the package's name, which no build reads if the `package.st` is
/// in another one: everything saved was gone after the next start. So a server that writes says which
/// folder to rename and doesn't start; what only reads takes the folder as it is.
#[test]
fn a_server_that_writes_wants_each_packages_folder_under_its_name() {
    let Some(kernel) = kernel() else { return };
    let project = scratch("folders");
    write(
        &project,
        &[
            (
                "project.st",
                "Project { #name : 'Shop', #run : '3 orderUp' }",
            ),
            (
                "src/Laden/package.st",
                "\"Orders.\"\nPackage { #name : #Shop, #requires : [ #'Kernel-Objects' ] }",
            ),
            (
                "src/Laden/Object.extension.st",
                "Extension { #name : #Object }\n\n{ #category : #'*Shop' }\nObject >> orderUp [\n\t^ 1\n]\n",
            ),
        ],
    );
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let ran = run(&["run", "--project", p, "--kernel", k]);
    assert_eq!(ran.status.code(), Some(0), "{}", text(&ran.stderr));
    for command in [
        &["serve", "--project", p, "--kernel", k, "--port", "0"][..],
        &[
            "serve",
            "--sources-dir",
            project.join("src").to_str().unwrap(),
            "--port",
            "0",
        ][..],
    ] {
        let refused = run(command);
        assert_eq!(refused.status.code(), Some(1), "{command:?}");
        let err = text(&refused.stderr);
        assert!(
            err.contains("names the package Shop, and what is saved")
                && err.contains("Rename the folder Laden to Shop, and start again"),
            "{command:?}: {err}"
        );
    }
    let _ = std::fs::remove_dir_all(&project);
}

/// ADR-035 B.7 (D119 question 5 (a)): the application's class-side `initialize` runs after the
/// boot in an ordinary process, under ADR-011 E.3 as a run-time class's: an `initialize` that
/// stores a fresh identity object into a class variable — which the privileged boot process
/// would have allowed, its allocations in region 0 — fails the build with the violation, naming
/// the class; one that stores a literal passes, and an extension of a kernel class answers.
/// `lint --project` reports a class without its comment citing no `CONTRIBUTING.md` (WS-K41).
#[test]
fn the_load_step_runs_the_applications_initialize_unprivileged() {
    let Some(kernel) = kernel() else { return };
    let project = scratch("load");
    write(
        &project,
        &[
            ("project.st", "Project { #name : 'Load', #sources : 'st' }"),
            (
                "st/Load/package.st",
                "\"The load step's probe.\"\nPackage { #name : #Load, #requires : [ #'Kernel-Collections', #'Kernel-Tests' ] }",
            ),
            (
                "st/Load/Holder.class.st",
                "\"Holds a table.\"\nClass {\n\t#name : #Holder,\n\t#superclass : #IdentityObject,\n\t#classVars : [ 'Table' ],\n\t#category : 'Load'\n}\n\n{ #category : #'class initialization' }\nHolder class >> initialize [\n\tTable := OrderedCollection new\n]\n",
            ),
        ],
    );
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let failed = run(&["build", "--project", p, "--kernel", k]);
    assert_eq!(failed.status.code(), Some(1));
    let err = text(&failed.stderr);
    assert!(
        err.contains("the load step's Holder class >> initialize failed")
            && err.contains("BoundaryViolation"),
        "{err}"
    );
    assert!(!project.join("build/Load.mtimage").exists());
    write(
        &project,
        &[
            (
                "st/Load/Holder.class.st",
                "\"Holds a table.\"\nClass {\n\t#name : #Holder,\n\t#superclass : #IdentityObject,\n\t#classVars : [ 'Table' ],\n\t#category : 'Load'\n}\n\n{ #category : #'class initialization' }\nHolder class >> initialize [\n\tTable := #(1 2 3)\n]\n\n{ #category : #accessing }\nHolder class >> table [\n\t^ Table\n]\n",
            ),
            (
                "st/Load/Object.extension.st",
                "Extension { #name : #Object }\n\n{ #category : #'*Load' }\nObject >> isLoadProbe [\n\t^ true\n]\n",
            ),
            (
                "st/Load/ActorTest.extension.st",
                "Extension { #name : #ActorTest }\n\n{ #category : #'*Load-tests' }\nActorTest >> testLoadProbe [\n\tself assert: 3 isLoadProbe\n]\n",
            ),
        ],
    );
    let built = run(&["build", "--project", p, "--kernel", k]);
    assert!(
        built.status.success(),
        "{}: {}",
        built.status,
        text(&built.stderr)
    );
    let ran = run(&[
        "run",
        "--project",
        p,
        "--kernel",
        k,
        "--eval",
        "{ Holder table. 3 isLoadProbe. RuntimeDiagnostics isSealed: Holder }",
    ]);
    assert!(ran.status.success(), "{}", text(&ran.stderr));
    assert_eq!(text(&ran.stdout).trim_end(), "#(#(1 2 3) true true)");
    // Slice WS-K41 (WS-K39's finding): `lint --project`'s comment checks cite no
    // `CONTRIBUTING.md`, which a project lacks — a class without its comment is a finding.
    write(
        &project,
        &[(
            "st/Load/Bare.class.st",
            "Class { #name : #Bare, #superclass : #IdentityObject, #category : 'Load' }\n",
        )],
    );
    let linted = run(&["lint", "--project", p, "--kernel", k]);
    let out = text(&linted.stdout);
    assert_eq!(
        linted.status.code(),
        Some(1),
        "{out}{}",
        text(&linted.stderr)
    );
    assert!(
        out.contains(
            "Bare.class.st:1: missing-class-comment: the class Bare has no class comment; write \
             what it is for in double quotes before `Class {`"
        ) && !out.contains("CONTRIBUTING"),
        "{out}"
    );
    std::fs::remove_file(project.join("st/Load/Bare.class.st")).unwrap();
    // The application's test added to a kernel test class runs with the application's, and that
    // class's own tests do not (the review's n5).
    let tested = run(&["test", "--project", p, "--kernel", k]);
    let out = text(&tested.stdout);
    assert!(tested.status.success(), "{out}{}", text(&tested.stderr));
    assert!(
        out.contains("Kernel-Tests.ActorTest>>testLoadProbe ... ok")
            && out.contains("1 tests: 1 passed"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&project);
}

/// A method's name may begin with any letter (ADR-021's amendment on it): the load step installs
/// such methods, a program sends and performs them, and the image proves its sources.
#[test]
fn a_methods_name_may_begin_with_any_letter() {
    let Some(kernel) = kernel() else { return };
    let project = scratch("letters");
    let konto = [
        ("Konto class >> öffne", "^ self new setze: 0"),
        ("Konto >> setze: anInteger", "stand := anInteger"),
        ("Konto >> änder", "^ stand"),
        ("Konto >> ändere: anInteger", "stand := anInteger"),
        (
            "Konto >> ändere: old zu: new",
            "stand = old ifTrue: [ stand := new ]",
        ),
        ("Konto >> 数える", "^ stand + 1"),
    ]
    .map(|(pattern, body)| format!("\n{{ #category : #probes }}\n{pattern} [\n\t{body}\n]\n"))
    .concat();
    write(
        &project,
        &[
            (
                "project.st",
                "Project { #name : 'Letters', #sources : 'st' }",
            ),
            (
                "st/Letters/package.st",
                "\"Methods named with other letters.\"\nPackage { #name : #Letters, #requires : [ #'Kernel-Objects' ] }",
            ),
            (
                "st/Letters/Konto.class.st",
                &format!(
                    "\"An account.\"\nClass {{\n\t#name : #Konto,\n\t#superclass : #IdentityObject,\n\t#instVars : [ 'stand' ],\n\t#category : 'Letters'\n}}\n{konto}"
                ),
            ),
        ],
    );
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    for command in ["build", "verify"] {
        let done = run(&[command, "--project", p, "--kernel", k]);
        let err = text(&done.stderr);
        assert!(
            done.status.success(),
            "{command}: {}{err}",
            text(&done.stdout)
        );
    }
    let ran = run(&[
        "run",
        "--project",
        p,
        "--kernel",
        k,
        "--eval",
        "| k | k := Konto öffne. k ändere: 3; ändere: 3 zu: 4. \
         { k änder. k perform: #änder. k 数える. (Konto >> #ändere:zu:) numArgs }",
    ]);
    assert!(ran.status.success(), "{}", text(&ran.stderr));
    assert_eq!(text(&ran.stdout).trim_end(), "#(4 4 5 2)");
    let _ = std::fs::remove_dir_all(&project);
}

/// ADR-035 K.9's WS-MV1 row (the administrator's decision D140): the load step installs the
/// application's methods through the private primitive method, which announces nothing, before
/// anything subscribes — the built image's stream starts empty, `seq` 0 —, while in the running
/// image the primitive's own selector, `primAddSelector:withMethod:`, announces its change.
#[test]
fn the_load_step_announces_nothing_and_the_primitives_own_selectors_do() {
    let Some(kernel) = kernel() else { return };
    let project = shapes("announce");
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let ran = run(&[
        "run",
        "--project",
        p,
        "--kernel",
        k,
        "--eval",
        "| before after | before := SystemChangeNotifier latestSeq. \
         Square primAddSelector: #mv1Probe withMethod: \
             (Compiler compile: 'mv1Probe ^ 1' in: Square classified: #probes). \
         after := SystemChangeNotifier latestSeq. \
         { before. after - before. ((SystemChangeNotifier changesSince: before) at: 2) first selector }",
    ]);
    assert!(ran.status.success(), "{}", text(&ran.stderr));
    assert_eq!(text(&ran.stdout).trim_end(), "#(0 1 #mv1Probe)");
    let _ = std::fs::remove_dir_all(project.parent().unwrap_or(&project));
}

/// `run --project … --build-dir <dir>` processes started at once on one project, each with its own
/// directory (ADR-T01 F row H12, TESSERA's decision T28).
fn start_in_build_dir(project: &Path, kernel: &Path, dir: &Path, more: &[&str]) -> Child {
    manytalk()
        .args([
            "run",
            "--project",
            project.to_str().unwrap(),
            "--kernel",
            kernel.to_str().unwrap(),
            "--build-dir",
            dir.to_str().unwrap(),
        ])
        .args(more)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs")
}

/// What a build directory holds, sorted.
fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// ADR-T01 F row H12 (TESSERA's decision T28): two `run --project … --build-dir` processes
/// started at once on one project each build the project's image into their own directory — one
/// made by the build, one that exists — and answer from it; nothing lands in the project's
/// `build/`, and each directory holds its image alone, the atomic write's temporary file renamed.
#[test]
fn processes_with_build_directories_of_their_own_share_a_project() {
    let Some(kernel) = kernel() else { return };
    let project = shapes("build-dirs");
    let nodes = project.parent().unwrap().join("nodes");
    let (a, b) = (nodes.join("a"), nodes.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    let expression = ["--eval", "{ (Square side: 4) area. ShapeCatalog kinds }"];
    let started = [
        start_in_build_dir(&project, &kernel, &a, &expression),
        start_in_build_dir(&project, &kernel, &b, &expression),
    ];
    for (child, dir) in started.into_iter().zip([&a, &b]) {
        let output = child.wait_with_output().unwrap();
        let err = text(&output.stderr);
        assert!(output.status.success(), "{}: {err}", dir.display());
        assert_eq!(text(&output.stdout), "#(16 #(#Square #Rect))\n");
        assert!(
            err.contains(&format!(
                "manytalk run: built {}",
                dir.join("Shapes.mtimage").display()
            )),
            "{err}"
        );
        assert_eq!(entries(dir), ["Shapes.mtimage"]);
    }
    assert!(
        !project.join("build").exists(),
        "the project's build/ is untouched"
    );
    let _ = std::fs::remove_dir_all(project.parent().unwrap());
}

/// ADR-T01 F row H12 (T28), TESSERA's TM3 node as it is started: `run --project … --build-dir
/// <dir> --no-step-limit --eval <serve>`, two at once on one project, one under the parallel
/// executor. Each serves — its Transcript on standard output while it runs — until a signal stops
/// it with the signal's default action (`SIGTERM`, `SIGINT`); the project's `build/` stays
/// untouched and each directory holds its image alone.
#[cfg(unix)]
#[test]
fn nodes_serve_until_a_signal_stops_them() {
    use std::io::BufRead;
    use std::os::unix::process::ExitStatusExt;
    use std::time::{Duration, Instant};
    let Some(kernel) = kernel() else { return };
    let project = shapes("nodes");
    let nodes = project.parent().unwrap().join("nodes");
    let serve = |name: &str| {
        format!(
            "Transcript show: 'node {name} up'; cr. \
             [ true ] whileTrue: [ SystemClock sleepMillis: 20 ]"
        )
    };
    let (serve_1, serve_2) = (serve("1"), serve("2"));
    let started = [
        (
            "1",
            "-TERM",
            15,
            start_in_build_dir(
                &project,
                &kernel,
                &nodes.join("1"),
                &["--no-step-limit", "--eval", &serve_1],
            ),
        ),
        (
            "2",
            "-INT",
            2,
            start_in_build_dir(
                &project,
                &kernel,
                &nodes.join("2"),
                &["--no-step-limit", "--parallel", "--eval", &serve_2],
            ),
        ),
    ];
    for (name, signal, number, mut node) in started {
        let (lines, received) = std::sync::mpsc::channel();
        let out = node.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        let first = received.recv_timeout(Duration::from_secs(120));
        if first.as_deref() != Ok(format!("node {name} up").as_str()) {
            let _ = node.kill();
            let output = node.wait_with_output().unwrap();
            panic!("node {name}: {first:?}\n{}", text(&output.stderr));
        }
        assert!(node.try_wait().unwrap().is_none(), "node {name} ended");
        let killed = Command::new("/bin/kill")
            .arg(signal)
            .arg(node.id().to_string())
            .status()
            .unwrap();
        assert!(killed.success());
        let deadline = Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = node.try_wait().unwrap() {
                break status;
            }
            if Instant::now() > deadline {
                let _ = node.kill();
                panic!("{signal} did not stop node {name}");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(status.signal(), Some(number), "node {name}: {status:?}");
        assert_eq!(entries(&nodes.join(name)), ["Shapes.mtimage"]);
    }
    assert!(
        !project.join("build").exists(),
        "the project's build/ is untouched"
    );
    let _ = std::fs::remove_dir_all(project.parent().unwrap());
}

/// The usage rules (exit status 2): `--kernel` needs `--project`; `--image` and `--sources-dir`
/// are no `--project` options; `--project` names the roots, so a root beside it is refused;
/// `run`'s `--build-dir` needs `--project` and is `run`'s alone (ADR-T01 F row H12); a
/// directory without `project.st` is no project (exit status 1).
#[test]
fn the_project_options_and_their_usage_errors() {
    for (args, expected) in [
        (
            vec!["build", "corpus", "--kernel", "k", "-o", "x"],
            "needs `--project`",
        ),
        (
            vec!["build", "corpus", "--project", "p"],
            "unexpected argument `corpus`",
        ),
        (
            vec!["run", "--project", "p", "--image", "i"],
            "`--image` is not a --project option",
        ),
        (
            vec!["test", "--project", "p", "--image", "i"],
            "`--image` is not a --project option",
        ),
        (
            vec!["serve", "--project", "p", "--sources-dir", "s"],
            "`--sources-dir` is not a --project option",
        ),
        (vec!["lint", "--kernel", "k", "corpus"], "needs `--project`"),
        (
            vec!["lint", "--project", "p", "corpus"],
            "unexpected argument `corpus`",
        ),
        (
            vec!["verify", "--project", "p", "a", "b"],
            "at most an image path",
        ),
        (vec!["run", "--project"], "--project needs a directory"),
        // ADR-T01 F row H12 (T28): `run`'s build directory belongs to a project.
        (
            vec!["run", "--build-dir", "b", "--eval", "3"],
            "`--build-dir` needs `--project`",
        ),
        (
            vec!["run", "--build-dir", "b", "--image", "i", "--eval", "3"],
            "`--build-dir` needs `--project`",
        ),
        (
            vec!["run", "--project", "p", "--build-dir", "b", "--image", "i"],
            "`--image` is not a --project option",
        ),
        (
            vec!["test", "--project", "p", "--build-dir", "b"],
            "unknown test option `--build-dir`",
        ),
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let err = text(&output.stderr);
        assert!(err.contains(expected), "{args:?}: {err}");
    }
    let empty = scratch("empty");
    let output = run(&[
        "build",
        "--project",
        empty.to_str().unwrap(),
        "--kernel",
        "corpus",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("project.st is missing"));
    let _ = std::fs::remove_dir_all(&empty);
}

/// Writes a generated application into `project`: `classes` classes `SizeEdge<i>` directly under
/// `IdentityObject` — the boot's walk visits each —, spread over `packages` packages
/// `SizeEdge-<p>`, each class with an instance method and a class-side method of selectors of
/// their own, so that the load step checks and installs two methods a class.
fn generated_application(project: &Path, classes: usize, packages: usize) {
    let mut files = vec![(
        "project.st".to_string(),
        "Project { #name : 'SizeEdge', #sources : 'src' }\n".to_string(),
    )];
    for p in 0..packages {
        files.push((
            format!("src/SizeEdge-{p}/package.st"),
            format!(
                "\"A generated package.\"\nPackage {{ #name : #'SizeEdge-{p}', #requires : [ #'Kernel-Objects' ] }}\n"
            ),
        ));
    }
    for i in 0..classes {
        let p = i % packages;
        files.push((
            format!("src/SizeEdge-{p}/SizeEdge{i}.class.st"),
            format!(
                "\"A generated class.\"\nClass {{\n\t#name : #SizeEdge{i},\n\t#superclass : #IdentityObject,\n\t#category : 'SizeEdge-{p}'\n}}\n\n{{ #category : #accessing }}\nSizeEdge{i} >> edge{i} [\n\t^ {i}\n]\n\n{{ #category : #'instance creation' }}\nSizeEdge{i} class >> newEdge{i} [\n\t^ self new\n]\n"
            ),
        ));
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, contents)| (path.as_str(), contents.as_str()))
        .collect();
    write(project, &files);
}

/// `build --project` of a generated application of `classes` classes in `packages` packages:
/// the build's standard output, and the boot's steps read from its line `boot: Smalltalk
/// bootstrapExcept: done in … s, N steps`.
fn build_generated(name: &str, kernel: &Path, classes: usize, packages: usize) -> (String, u64) {
    let project = scratch(name);
    generated_application(&project, classes, packages);
    let built = run(&[
        "build",
        "--project",
        project.to_str().unwrap(),
        "--kernel",
        kernel.to_str().unwrap(),
    ]);
    let out = text(&built.stdout);
    assert!(
        built.status.success(),
        "{classes} classes: {out}{}",
        text(&built.stderr)
    );
    let steps = out
        .lines()
        .find_map(|line| line.strip_prefix("boot: Smalltalk bootstrapExcept: done in "))
        .and_then(|rest| rest.split(", ").nth(1))
        .and_then(|steps| steps.strip_suffix(" steps"))
        .and_then(|steps| steps.parse().ok())
        .unwrap_or_else(|| panic!("no boot steps in: {out}"));
    let _ = std::fs::remove_dir_all(&project);
    (out, steps)
}

/// The size audit's F22 and F23 (slice WS-K94), the failing case: an application of 4 000
/// classes (8 000 methods, in 8 packages) builds. The boot's walk tested each class it visited
/// against every application class, O((K + A) × A), and `bootstrapExcept:` exhausted the step
/// budget at 4 000 classes; the load step looked each method's selector up by a copy and scan of
/// the whole symbol table, O(M × S).
#[test]
fn an_application_of_4000_classes_builds() {
    let Some(kernel) = kernel() else { return };
    let (out, steps) = build_generated("edge4000", &kernel, 4_000, 8);
    assert!(
        out.contains("load: 8000 methods of the application installed after the boot (8000 checked absent before)")
            && out.contains("of 4000 classes"),
        "{out}"
    );
    assert!(steps > 0, "{out}");
}

/// The size audit's F22 (slice WS-K94), counted: the boot's steps grow with an application's
/// classes linearly, a bounded number of steps a class whatever the kernel's and the
/// application's sizes. Three applications of A, 2A and 4A classes: the steps the second A
/// classes add and those the next 2A add, a class each, are under `PER_CLASS` and within a
/// quarter of each other: about 305 and 318 today. The walk that scanned the application's
/// classes at every class it visited added some 20 steps a class for each kernel and application
/// class: 30 484 and 41 359 a class with today's kernel, the test failing at both bounds.
#[test]
fn the_boots_steps_grow_linearly_with_the_applications_classes() {
    /// The most steps the boot may spend on one application class: its lookup by name, its
    /// entry in the walk's dictionary and its visit (about 310 today).
    const PER_CLASS: u64 = 1_000;
    let Some(kernel) = kernel() else { return };
    let a = 250;
    let (_, first) = build_generated("edge-a", &kernel, a, 2);
    let (_, second) = build_generated("edge-2a", &kernel, 2 * a, 2);
    let (_, third) = build_generated("edge-4a", &kernel, 4 * a, 2);
    let per_class = |from: u64, to: u64, classes: usize| {
        assert!(to > from, "{from} → {to} steps");
        (to - from) / classes as u64
    };
    let (low, high) = (per_class(first, second, a), per_class(second, third, 2 * a));
    println!(
        "boot steps: {first} at {a} classes, {second} at {}, {third} at {}; {low} and {high} a class",
        2 * a,
        4 * a
    );
    assert!(
        low <= PER_CLASS && high <= PER_CLASS,
        "{low} and {high} steps a class, at most {PER_CLASS}"
    );
    assert!(
        high * 4 <= low * 5 && low * 4 <= high * 5,
        "{low} and {high} steps a class: the cost of a class grew with the application"
    );
}

/// ADR-T01 D.6 as amended: no image holds a TESSERA home, so no two systems go on with one and give
/// out the same OIDs. A copy of `tessera/` gets a class whose class-side `initialize`, which the
/// load step runs, starts one of the actors that serve a deployment — the identity authority, a
/// home's log, a home whose authority has ended, a simulated group — and the build is refused each
/// time with the actor's name, no image written (`TesseraImageGuard`). The same class without an
/// actor builds.
#[test]
fn no_image_carries_a_home_its_log_or_its_authority() {
    let Some(kernel) = kernel() else { return };
    let project = scratch("home-in-image").join("tessera");
    copy_tree(&repo_root().join("tessera/src"), &project.join("src"));
    write(
        &project,
        &[
            ("project.st", "Project { #name : 'Homes' }"),
            (
                "src/Case-Homes/package.st",
                "\"A case of project.rs.\"\nPackage { #name : #'Case-Homes', \
                 #requires : [ #'Tessera-Examples', #'Tessera-Simulation' ] }",
            ),
        ],
    );
    // Each case keeps what it starts: an actor that nothing reaches is reclaimed before the save.
    let spawned = "(Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | \
                   spec name: 'case authority'; arguments: 'deployment' utf8Encoded ]))";
    let authority = format!("Kept := {spawned} reference");
    let log = "Kept := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | \
               spec name: 'case log'; arguments: 'group' utf8Encoded ])) reference";
    let home = format!(
        "| control authority |\n\tcontrol := {spawned}.\n\tauthority := control reference.\n\t\
         Kept := TesseraHome spawnWith: \
         (TesseraHomeConfiguration home: (authority request: #createHome) observation value \
         timeline: 1 group: 'group' utf8Encoded root: #TesseraStock classes: #(#TesseraStock) \
         serials: #(1 9) effects: #(1 9) manifest: #[] \
         credential: (authority request: #credentialBytes) observation value \
         floor: (authority request: #floorBytes) observation value) log: authority.\n\tcontrol close"
    );
    let cases = [
        (
            authority.as_str(),
            Some("actor 'case authority' holds a region"),
        ),
        (log, Some("actor 'case log' holds a region")),
        (home.as_str(), Some("actor 'tessera home 1' holds a region")),
        (
            "Kept := TesseraWorld spawnSeed: 1 voters: 3",
            Some("actor 'tessera world' holds a region"),
        ),
        ("Kept := nil", None),
    ];
    let image = project.join("homes.mtimage");
    for (starts, refusal) in cases {
        write(
            &project,
            &[(
                "src/Case-Homes/CaseHomes.class.st",
                &format!(
                    "\"A case of project.rs.\"\nClass {{\n\t#name : #CaseHomes,\n\t#superclass : \
                     #IdentityObject,\n\t#classVars : [ 'Kept' ],\n\t#category : 'Case-Homes'\n}}\n\n\
                     {{ #category : #'class initialization' }}\nCaseHomes class >> initialize [\n\t\
                     {starts}\n]\n"
                ),
            )],
        );
        let built = run(&[
            "build",
            "--project",
            project.to_str().unwrap(),
            "--kernel",
            kernel.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ]);
        let err = text(&built.stderr);
        match refusal {
            Some(refusal) => {
                assert_eq!(built.status.code(), Some(1), "{starts}: {err}");
                assert!(err.contains(refusal), "{starts}: {err}");
                assert!(!image.exists(), "{starts}: an image was written");
            }
            None => {
                assert!(built.status.success(), "{starts}: {err}");
                assert!(image.exists());
            }
        }
    }
    let _ = std::fs::remove_dir_all(project.parent().unwrap());
}
