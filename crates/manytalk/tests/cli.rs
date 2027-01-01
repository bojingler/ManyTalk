//! The CLI on the built binary: build → inspect → verify over the repository corpus, verify
//! failing after an edit of a copy, the usage errors, and a reader of standard output that closes
//! early (slice WS-K7).

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Output, Stdio};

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

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manytalk-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn build_inspect_verify_the_corpus() {
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = temp_dir("build");
    let image = dir.join("kernel.mtimage");
    let corpus_text = corpus.to_str().unwrap();
    let image_text = image.to_str().unwrap();

    let built = manytalk(&["build", corpus_text, "-o", image_text]);
    assert!(built.status.success(), "{}", stderr(&built));
    let out = stdout(&built);
    assert!(out.contains("methods"), "{out}");
    assert!(out.contains("corpus hash"), "{out}");
    assert!(out.contains("boot: Smalltalk bootstrap done"), "{out}");
    assert!(image.is_file());
    // Byte-identical across builds, boot phase included.
    let again = dir.join("again.mtimage");
    let built = manytalk(&["build", corpus_text, "-o", again.to_str().unwrap()]);
    assert!(built.status.success(), "{}", stderr(&built));
    assert_eq!(
        std::fs::read(&image).unwrap(),
        std::fs::read(&again).unwrap(),
        "two builds differ"
    );

    let inspected = manytalk(&["inspect", image_text]);
    assert!(inspected.status.success(), "{}", stderr(&inspected));
    let out = stdout(&inspected);
    assert!(out.contains("bytecode version: 2"), "{out}");
    assert!(out.contains("corpus hash:"), "{out}");
    assert!(out.contains("with sources"), "{out}");
    assert!(out.contains("boot:             done"), "{out}");
    // Layout version 7 (ADR-019 A.2): TransactionFailure, AccessSuspended and SharedRegion;
    // version 8 (ADR-021 F.1, slice M7.0): the declarations record's `{ name. form }` pairs;
    // version 9 (ADR-021 E.4 b, slice WS-A11.3): the ASCII kind, which most byte values carry;
    // version 10 (ADR-023 B.2, D.2, slice WS-W2.1): the weak format under the weak policy;
    // version 11 (D205, slice WS-PF6): H0 bit 7, RESIZED;
    // version 12 (ADR-038 B, slice WS-S1): the symbol table hashed, its tombstones counted;
    // version 14, with image format 3 (ADR-042 B): LiteralArray, the class of array literals, and
    // the three classes of the restart offers (ADR-041 M);
    // version 15, with image format 4 (ADR-T01 D.1, slice tessera-hood-standin): H0.6 marks a
    // stand-in, and the well-known classes 80-81 are RemoteObject and RemoteStandIn;
    // version 16, with image format 4 (§4.14.1, §4.11.2): slots for the registered ranges of a shared
    // storage, and another one for what a footprint's descriptor covers;
    // version 17, with image format 5 (ADR-001's amendment on SmallFloats): a Float that fits is an
    // immediate.
    assert!(
        out.contains("well-known classes: 82 of 82 present"),
        "{out}"
    );
    assert!(out.contains("layout version:   17"), "{out}");
    assert!(out.contains("format version:   5"), "{out}");
    assert!(out.contains("of the ASCII kind"), "{out}");
    assert!(out.contains("segment 2 (heap)"), "{out}");
    assert!(out.contains("descriptors:      "), "{out}");
    assert!(out.contains("value domains:    next nominal id"), "{out}");
    // ADR-017 H: the actors the boot phase spawns travel in the image idle (roots 1 and 2): the
    // system services of ADR-017 J — `PackageManager` the third since slice WS-C8.1 (ADR-021
    // C.1) — and the one Kernel-Tests spawns.
    assert!(out.contains("persisted roots:  3"), "{out}");
    assert!(out.contains("actors:           4"), "{out}");
    assert!(
        out.contains("'Transcript' accepting, mailbox 1024 (wait), 1 region"),
        "{out}"
    );
    assert!(
        out.contains("'SystemChangeNotifier' accepting, mailbox 1024 (wait), 1 region"),
        "{out}"
    );
    assert!(
        out.contains("'PackageManager' accepting, mailbox 1024 (wait), 1 region"),
        "{out}"
    );
    assert!(
        // Spawned without a spec: the published default capacity, rejecting (slice A14).
        out.contains("'persisted' accepting, mailbox 1024 (reject), 1 region"),
        "{out}"
    );
    // ADR-022 B.4 (slice WS-B8.1): the census of the static candidacy summary over every method
    // of the image, as many as the report's methods line counts.
    let report = mt_boot::inspect_image(&std::fs::read(&image).unwrap()).unwrap();
    assert!(
        out.contains(&format!(
            "speculable methods: {} of {} (by their bytecode)",
            report.speculable_methods, report.methods
        )),
        "{out}"
    );
    assert!(report.speculable_methods > 0 && report.speculable_methods < report.methods);

    let verified = manytalk(&["verify", corpus_text, image_text]);
    assert!(verified.status.success(), "{}", stdout(&verified));
    assert!(stdout(&verified).contains("ok:"), "{}", stdout(&verified));

    // ADR-039 G, D201 (1) (slice WS-S1): an image of another image format is refused by every
    // command that reads one, the message naming the image and the remedy: one of format 4, 0.11's,
    // in which every Float is an object (ADR-005's note on layout 17), one of format 3, 0.10's, whose
    // kernel reads the slots of a footprint's descriptor as the runtime filled them then (the note on
    // layout 16), and one of the first format. By the same field 0.11's binary refuses an image of
    // today, whose Floats it would take for nothing.
    let other = dir.join("other.mtimage");
    let mut bytes = std::fs::read(&image).unwrap();
    assert_eq!(
        bytes[8..16],
        5u64.to_le_bytes(),
        "the image records format 5"
    );
    let other_text = other.to_str().unwrap();
    for format in [4u64, 3, 1] {
        bytes[8..16].copy_from_slice(&format.to_le_bytes());
        std::fs::write(&other, &bytes).unwrap();
        for args in [
            &["verify", corpus_text, other_text][..],
            &["inspect", other_text],
            &["run", "--image", other_text, "--eval", "3 + 4"],
            &["test", "--image", other_text, "--filter", "RuntimeTables"],
            &["serve", "--image", other_text, "--port", "0"],
            &["mcp", "--image", other_text, "--list-tools"],
        ] {
            let refused = manytalk(args);
            assert!(!refused.status.success(), "{args:?}");
            let err = stderr(&refused);
            assert!(
                err.contains(&format!(
                    "{other_text}: unsupported image format version {format}: this ManyTalk reads \
                     format 5; rebuild it with `manytalk build` (or `build --project`)"
                )),
                "{args:?}: {err}"
            );
            assert!(!err.contains("panicked"), "{err}");
        }
    }
    // `mcp` as a client starts it, its input held open: the request is answered that the image did
    // not start, and standard error says why.
    let mut server = common::manytalk_command()
        .args(["mcp", "--image", other_text])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    let request = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#;
    writeln!(input, "{request}").unwrap();
    let mut answer = String::new();
    BufReader::new(server.stdout.take().unwrap())
        .read_line(&mut answer)
        .unwrap();
    drop(input);
    let refused = server.wait_with_output().unwrap();
    assert!(answer.contains("The image did not start"), "{answer}");
    assert!(!refused.status.success());
    let err = stderr(&refused);
    assert!(
        err.contains(&format!("{other_text}: unsupported image format version 1")),
        "{err}"
    );
    std::fs::remove_file(&other).unwrap();

    // ADR-023 D.2, G.8 (slice WS-W2.1, and as amended): an image of another runtime layout than
    // this build's — an older one, 16, and a newer one, 18: the same image with the flags' low
    // sixteen bits saying so — or of another bytecode version is refused by every command that
    // would run it, with the remedy, as one of another format is; by `verify` with the mismatch,
    // which names both versions; and `inspect` still reads it and notes the versions this build
    // expects.
    let old = dir.join("versions.mtimage");
    let old_text = old.to_str().unwrap();
    let fresh = std::fs::read(&image).unwrap();
    let (bytecode_at, flags_at) = (8 + 8, 8 + 8 + 8 + 8 + 32);
    assert_eq!(
        (
            fresh[bytecode_at..][..2].to_vec(),
            fresh[flags_at..][..2].to_vec()
        ),
        (vec![2, 0], vec![17, 0]),
        "the image records bytecode version 2 and runtime layout 17"
    );
    for (at, number, refusal, reads, compares, mismatch) in [
        (
            flags_at,
            16u8,
            "unsupported runtime layout version 16: this ManyTalk has runtime layout 17",
            "layout version:   16",
            "layout version:   image 16, this build 17",
            "mismatch: runtime layout version",
        ),
        (
            flags_at,
            18,
            "unsupported runtime layout version 18: this ManyTalk has runtime layout 17",
            "layout version:   18",
            "layout version:   image 18, this build 17",
            "mismatch: runtime layout version",
        ),
        (
            bytecode_at,
            3,
            "unsupported bytecode version 3: this ManyTalk has bytecode version 2",
            "bytecode version: 3",
            "bytecode version: image 3, this build 2",
            "mismatch: bytecode version",
        ),
    ] {
        let mut bytes = fresh.clone();
        bytes[at] = number;
        std::fs::write(&old, &bytes).unwrap();
        for args in [
            &["run", "--image", old_text, "--eval", "3 + 4"][..],
            &["test", "--image", old_text, "--filter", "RuntimeTables"],
            &["serve", "--image", old_text, "--port", "0"],
            &["mcp", "--image", old_text, "--list-tools"],
        ] {
            let refused = manytalk(args);
            let err = stderr(&refused);
            assert!(!refused.status.success(), "{refusal}, {args:?}: {err}");
            assert!(
                err.contains(&format!(
                    "{old_text}: {refusal}; rebuild it with `manytalk build` (or `build --project`)"
                )),
                "{args:?}: {err}"
            );
            assert!(!err.contains("panicked"), "{err}");
        }
        let verified = manytalk(&["verify", corpus_text, old_text]);
        assert_eq!(verified.status.code(), Some(1));
        let out = stdout(&verified);
        assert!(out.contains(compares), "{out}");
        assert!(out.contains(mismatch), "{out}");
        assert!(out.contains("verify failed"), "{out}");
        let inspected = manytalk(&["inspect", old_text]);
        assert!(inspected.status.success(), "{}", stderr(&inspected));
        let out = stdout(&inspected);
        assert!(out.contains(reads), "{out}");
        assert!(
            out.contains("note: this build expects bytecode version 2 and layout version 17"),
            "{out}"
        );
    }
    std::fs::remove_file(&old).unwrap();

    // Without sources the image is smaller and says so.
    let small = dir.join("small.mtimage");
    let built = manytalk(&[
        "build",
        corpus_text,
        "-o",
        small.to_str().unwrap(),
        "--no-sources",
        "--salt",
        "0x1234",
        "--id-key",
        "99",
    ]);
    assert!(built.status.success(), "{}", stderr(&built));
    assert!(std::fs::metadata(&small).unwrap().len() < std::fs::metadata(&image).unwrap().len());
    let inspected = manytalk(&["inspect", small.to_str().unwrap()]);
    let out = stdout(&inspected);
    assert!(out.contains("no sources"), "{out}");
    let preboot = dir.join("preboot.mtimage");
    let built = manytalk(&[
        "build",
        corpus_text,
        "-o",
        preboot.to_str().unwrap(),
        "--no-boot",
    ]);
    assert!(built.status.success(), "{}", stderr(&built));
    let inspected = manytalk(&["inspect", preboot.to_str().unwrap()]);
    assert!(
        stdout(&inspected).contains("boot:             not run"),
        "{}",
        stdout(&inspected)
    );
    assert!(
        out.contains("hash salt:        0x0000000000001234"),
        "{out}"
    );

    // Verify fails after an edit of a copy of the corpus.
    let edited = dir.join("corpus");
    copy_dir(&corpus, &edited);
    let object = edited.join("Kernel-Objects/Object.class.st");
    let mut text = std::fs::read_to_string(&object).unwrap();
    text.push_str("\n{ #category : #testing }\nObject >> isEdited [ ^ true ]\n");
    std::fs::write(&object, text).unwrap();
    let verified = manytalk(&["verify", edited.to_str().unwrap(), image_text]);
    assert_eq!(verified.status.code(), Some(1));
    let out = stdout(&verified);
    assert!(out.contains("mismatch: the corpus sources differ"), "{out}");
    assert!(out.contains("verify failed"), "{out}");

    // A corpus that does not compile: file:line:column errors and no image.
    let mut text = std::fs::read_to_string(&object).unwrap();
    text.push_str("\nObject >> broken [ ^ zork ]\n");
    std::fs::write(&object, text).unwrap();
    let broken = dir.join("broken.mtimage");
    let built = manytalk(&[
        "build",
        edited.to_str().unwrap(),
        "-o",
        broken.to_str().unwrap(),
    ]);
    assert_eq!(built.status.code(), Some(1));
    let err = stderr(&built);
    assert!(err.contains("Object.class.st:"), "{err}");
    assert!(err.contains("undeclared variable zork"), "{err}");
    assert!(err.contains("no image written"), "{err}");
    assert!(!broken.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn usage_and_unimplemented_commands() {
    let help = manytalk(&["--help"]);
    assert!(help.status.success());
    assert!(stdout(&help).contains("Usage: manytalk"));
    let build_help = manytalk(&["help", "build"]);
    assert!(build_help.status.success());
    assert!(stdout(&build_help).contains("--no-sources"));
    // ADR-032 D.4 (D107, D109; slice WS-H6.1): the binary's help, the Windows build's included,
    // names `--gc-threads` for a busy machine and for large live heaps, in the general help and in
    // a command's.
    let run_help = manytalk(&["help", "run"]);
    assert!(run_help.status.success());
    for text in [stdout(&help), stdout(&run_help)] {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains("skips the count-up"), "{text}");
        assert!(
            text.contains("from about half a GiB live, give the cores less one"),
            "{text}"
        );
    }
    // ADR-021 G.2 (slice M7.0): the release version with the image format, bytecode and runtime
    // layout versions beside it, from `version` and from `--version` alike (ADR-005 says what each
    // runtime layout brought; 15 the stand-in of ADR-T01 D.1, 16 the ranges of a shared storage, 17 the
    // immediate Floats).
    let version = manytalk(&["version"]);
    assert!(version.status.success());
    assert_eq!(
        stdout(&version),
        "manytalk 0.11.0 (image format 5, bytecode 2, runtime layout 17)\n"
    );
    let flag = manytalk(&["--version"]);
    assert!(flag.status.success());
    assert_eq!(stdout(&flag), stdout(&version));
    // The general help's first line names the series of that version, derived from the crate's
    // version as the version line is (slice WS-H2.3): `ManyTalk 0.11` for `0.11.0`.
    let series = stdout(&version)
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.rsplit_once('.'))
        .map(|(series, _)| series.to_owned())
        .expect("a version line");
    assert!(
        stdout(&help).starts_with(&format!(
            "manytalk — a parallel Smalltalk (ManyTalk {series}: build, "
        )),
        "{}",
        stdout(&help)
    );

    let none = manytalk(&[]);
    assert_eq!(none.status.code(), Some(2));
    // Where to begin, in a line of its own, and nothing that pushes it off the screen.
    let begin =
        "\nTo begin: manytalk serve --open, and the page docs/learn/01-the-first-expression.md\n";
    let said = stderr(&none);
    assert!(
        said.contains("a command is required") && said.contains(begin),
        "{said}"
    );
    assert!(said.lines().count() < 6, "{said}");
    assert!(stdout(&help).contains(begin), "{}", stdout(&help));
    let unknown = manytalk(&["frobnicate"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(stderr(&unknown).contains("unknown command"));
    let incomplete = manytalk(&["build", "corpus"]);
    assert_eq!(incomplete.status.code(), Some(2));
    assert!(stderr(&incomplete).contains("build needs -o <image>"));

    let pack = manytalk(&["--reference", "pack"]);
    assert_eq!(pack.status.code(), Some(2));
    assert!(stderr(&pack).contains("not implemented yet"));
    assert!(stderr(&pack).contains("reference mode"));
    assert_eq!(manytalk(&["pack"]).status.code(), Some(2));
    let serve_help = manytalk(&["help", "serve"]);
    assert!(serve_help.status.success());
    assert!(stdout(&serve_help).contains("--assets-dir"));
    let bad_port = manytalk(&["serve", "--port", "http"]);
    assert_eq!(bad_port.status.code(), Some(2));
    assert!(stderr(&bad_port).contains("not a port number"));
    // Slice WS-K25 (ADR-011 A's amendment of 2026-11-19): an option that would change nothing is
    // a usage error, exit status 2, before anything runs: its message, then the general help, on
    // standard error.
    for (words, message) in [
        (
            &["--seed", "7", "build", "corpus", "-o", "never.mtimage"][..],
            "`--seed` is not a build option",
        ),
        (
            &["--parallel", "lint", "corpus"][..],
            "`--parallel` is not a lint option",
        ),
        (
            &["verify", "corpus", "never.mtimage", "--parallel"][..],
            "`--parallel` needs `--fixpoint`",
        ),
        (
            &["run", "--eval", "3", "--seeds", "1..3"][..],
            "`--seeds` is not a run option",
        ),
        (
            &["serve", "--timeout", "5"][..],
            "`--timeout` is not a serve option",
        ),
        (&["test", "-o", "never.json"][..], "`-o` needs `--coverage`"),
        // Slice WS-K86: `--timings` plans the sessions of `--jobs` above 1 and nothing else.
        (
            &["test", "--timings", "t.json"][..],
            "`--timings` needs `--jobs <n>` above 1",
        ),
        (
            &["test", "--jobs", "0"][..],
            "`0` is not a job count between 1 and 1024",
        ),
    ] {
        let refused = manytalk(words);
        assert_eq!(refused.status.code(), Some(2), "{words:?}");
        let text = stderr(&refused);
        assert!(
            text.starts_with(&format!("manytalk: {message}")),
            "{words:?}: {text}"
        );
        assert!(text.contains("Usage: manytalk"), "{words:?}: {text}");
        assert!(stdout(&refused).is_empty(), "{words:?}");
    }
    let no_image = manytalk(&["serve", "--image", "/nonexistent/k.mtimage"]);
    assert_eq!(no_image.status.code(), Some(1));
    assert!(stderr(&no_image).contains("does not exist"));

    let missing = manytalk(&["inspect", "/nonexistent/x.mtimage"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(stderr(&missing).contains("cannot read"));
    let dir = temp_dir("garbage");
    let garbage = dir.join("garbage.mtimage");
    std::fs::write(&garbage, b"this is not an image at all, not even close").unwrap();
    let inspected = manytalk(&["inspect", garbage.to_str().unwrap()]);
    assert_eq!(inspected.status.code(), Some(1));
    assert!(stderr(&inspected).contains("not a ManyTalk image"));
    let verified = manytalk(&["verify", dir.to_str().unwrap(), garbage.to_str().unwrap()]);
    assert_eq!(verified.status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every allocation is followed by a collection that moves what may move, the kernel's symbols too
/// (`--gc-frozen-code off`), so that a reference the runtime holds across an allocation without a
/// root points nowhere: under both executors, the tests of the stand-ins that take a second or two
/// so. `remote_forward` had taken its selector before it made the Array of the arguments.
#[test]
fn a_send_to_a_stand_in_survives_a_collection_at_every_allocation() {
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = temp_dir("collections");
    let image = dir.join("kernel.mtimage");
    let image = image.to_str().unwrap();
    let built = manytalk(&["build", corpus.to_str().unwrap(), "-o", image]);
    assert!(built.status.success(), "{}", stderr(&built));
    let tests = [
        "testAForward",
        "testALevel1Copy",
        "testAResident",
        "testAStandIn",
        "testAWeak",
        "testACopyOfAStandIn",
        "testAnUnknown",
        "testAnUnroutedClass",
        "testAnother",
        "testBasicNew",
        "testClassAndReflection",
        "testEquality",
        "testIdentity",
        "testInlinedControl",
        "testPerform",
        "testReflection",
        "testTheHeader",
        "testTheMaker",
        "testTheProtocol",
    ]
    .map(|name| format!("RemoteStandInTest>>{name}"));
    let mut args = vec!["test", "--image", image, "--gc-frozen-code", "off"];
    args.extend(["--timeout", "120", "--jobs", "4"]);
    for name in &tests {
        args.extend(["--filter", name]);
    }
    for executor in [&[][..], &["--parallel", "--workers", "2"]] {
        let run = common::manytalk_command()
            .env("MANYTALK_GC_STRESS", "1")
            .args(&args)
            .args(executor)
            .output()
            .expect("the manytalk binary runs");
        let out = stdout(&run);
        assert!(run.status.success(), "{executor:?}: {out}{}", stderr(&run));
        assert!(out.contains("23 tests: 23 passed"), "{executor:?}: {out}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Runs `manytalk args` with its standard output a pipe whose read end is closed after the first
/// line, as `| head -1` closes it: the first line, the exit status and standard error.
fn first_line_then_close(args: &[&str]) -> (String, ExitStatus, String) {
    let mut child = common::manytalk_command()
        .args(args)
        .env("RUST_BACKTRACE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    let mut reader = BufReader::new(child.stdout.take().expect("standard output is a pipe"));
    let mut line = String::new();
    reader.read_line(&mut line).expect("the first line");
    // The read end closes here: every later write of the command meets a pipe without a reader.
    drop(reader);
    let mut err = String::new();
    child
        .stderr
        .take()
        .expect("standard error is a pipe")
        .read_to_string(&mut err)
        .expect("standard error");
    let status = child.wait().expect("the command ends");
    (line, status, err)
}

#[test]
fn a_reader_that_closes_early_ends_the_output_quietly() {
    // Slice WS-K7: `manytalk inspect <image> | head` panicked ("failed printing to stdout: Broken
    // pipe", exit status 101 and, under RUST_BACKTRACE, a backtrace). A command whose standard
    // output loses its reader now ends at its next write, quietly: exit status 141 — what a shell
    // reports for a process SIGPIPE stopped — and nothing on standard error. `inspect` writes its
    // last lines after it has looked up the image's primitives, and `run` echoes its second
    // Transcript line 300 ms after the first, so both write after the read end closed; a run that
    // finished writing before the close (status 0, which a pipe's buffer allows) is run again.
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = temp_dir("closed-pipe");
    let image = dir.join("kernel.mtimage");
    let built = manytalk(&[
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ]);
    assert!(built.status.success(), "{}", stderr(&built));
    let image = image.to_str().unwrap();
    let doit = "Transcript show: 'first'; cr; flush. SystemClock sleepMillis: 300. \
                Transcript show: 'second'; cr; flush. 7";
    let commands: [(&str, Vec<&str>, String); 2] = [
        ("inspect", vec!["inspect", image], format!("{image}:\n")),
        (
            "run",
            vec!["run", "--image", image, "--eval", doit],
            "first\n".to_string(),
        ),
    ];
    for (name, args, first) in commands {
        let mut stopped = false;
        for _ in 0..5 {
            let (line, status, err) = first_line_then_close(&args);
            assert_eq!(line, first, "{name}: the first line");
            assert_eq!(err, "", "{name}: standard error is empty");
            match status.code() {
                Some(141) => {
                    stopped = true;
                    break;
                }
                Some(0) => continue,
                other => panic!("{name}: exit status {other:?}, not 141"),
            }
        }
        assert!(stopped, "{name}: no run wrote after the reader had gone");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_build_whose_boot_phase_leaves_a_shared_region_writes_no_image() {
    // ADR-019 J.8 (§4.14.5; WS-A9.4): an image keeps region 0 as its only shared region, so a
    // save refuses while a shared region of ordinary objects the boot phase created is live.
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = temp_dir("shared-region");
    let edited = dir.join("corpus");
    copy_dir(&corpus, &edited);
    std::fs::write(
        edited.join("Kernel-Tests/SharedRegionAtBoot.class.st"),
        "\"A boot phase that creates a shared region of ordinary objects (ADR-019 J.8).\"\n\
         Class {\n\t#name : #SharedRegionAtBoot,\n\t#superclass : #IdentityObject,\n\
         \t#classVars : [ 'Region' ],\n\t#category : 'Kernel-Tests'\n}\n\n\
         { #category : #'class initialization' }\n\
         SharedRegionAtBoot class >> initialize [\n\tRegion := SharedRegion create\n]\n",
    )
    .unwrap();
    let image = dir.join("kernel.mtimage");
    let built = manytalk(&[
        "build",
        edited.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ]);
    assert_eq!(built.status.code(), Some(1), "{}", stdout(&built));
    let err = stderr(&built);
    assert!(
        err.contains("cannot save the image: a shared region is live"),
        "{err}"
    );
    assert!(!image.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The runtime writes the slots of a `StructuredFailure` by position (`structured_failure` in
/// `mt_core::layout`): a kernel that has them in another order compiles, and is refused by the build
/// instead of by the first scope that fails.
#[test]
fn a_kernel_whose_structured_failure_has_other_slots_is_not_built() {
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = temp_dir("structured-failure");
    let edited = dir.join("corpus");
    copy_dir(&corpus, &edited);
    let class = edited.join("Kernel-Structured/StructuredFailure.class.st");
    let text = std::fs::read_to_string(&class).unwrap();
    let swapped = text.replace("'omitted', 'truncated'", "'truncated', 'omitted'");
    assert_ne!(text, swapped);
    std::fs::write(&class, swapped).unwrap();
    let image = dir.join("kernel.mtimage");
    let built = manytalk(&[
        "build",
        edited.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ]);
    assert_eq!(built.status.code(), Some(1), "{}", stdout(&built));
    let err = stderr(&built);
    assert!(
        err.contains("StructuredFailure has no instance variable omitted at position 8"),
        "{err}"
    );
    assert!(!image.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Slice WS-M2 (ADR-039 I, D201 (5)): `--method-cache-sets N` fixes the sets of the session's
/// method caches, `MANYTALK_METHOD_CACHE_SETS` stands for it, the option winning; an unusable
/// variable is reported on standard error and ignored, an unusable option a usage error. Without
/// either the size follows the image's methods. `RuntimeDiagnostics methodCache` tells.
#[test]
fn the_method_caches_sets_are_the_options_then_the_variables_then_the_images() {
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = temp_dir("method-cache");
    let image = dir.join("kernel.mtimage");
    let image_text = image.to_str().unwrap();
    if !common::kernel_from_check(&image) {
        let built = manytalk(&["build", corpus.to_str().unwrap(), "-o", image_text]);
        assert!(built.status.success(), "{}", stderr(&built));
    }
    let run = |options: &[&str], variable: Option<&str>| {
        let mut command = common::manytalk_command();
        command.env_remove("MANYTALK_METHOD_CACHE_SETS");
        if let Some(value) = variable {
            command.env("MANYTALK_METHOD_CACHE_SETS", value);
        }
        // The answer of the process that asks and of a future's, a second worker's under
        // `--parallel`; the sum keeps both sending.
        let doit = "| there here | there := [ (1 to: 20000) inject: 0 into: [ :a :b | a + b ]. \
                    RuntimeDiagnostics methodCache ] future. here := RuntimeDiagnostics \
                    methodCache. { here. there value } printString";
        command
            .args(["run", "--image", image_text, "--eval", doit])
            .args(options)
            .output()
            .expect("the manytalk binary runs")
    };
    let own = run(&[], None);
    assert!(own.status.success(), "{}", stderr(&own));
    let answer = stdout(&own);
    let methods = answer
        .trim()
        .trim_matches(|c: char| !c.is_ascii_digit())
        .rsplit(' ')
        .next()
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_else(|| panic!("the methods in {answer}"));
    let expected = |sets: usize, fixed: bool| {
        let one = format!("#({sets} {fixed} {methods})");
        format!("{one} {one}")
    };
    let of_image = methods.div_ceil(8).next_power_of_two().clamp(1024, 16_384);
    assert!(answer.contains(&expected(of_image, false)), "{answer}");
    for parallel in [&["--reference"][..], &["--workers", "3"]] {
        let with = |sets: &'static str| [&["--method-cache-sets", sets], parallel].concat();
        for (options, variable, sets) in [
            (with("64"), None, 64),
            (with("65536"), Some("128"), 65_536),
            (parallel.to_vec(), Some("128"), 128),
        ] {
            let output = run(&options, variable);
            let answer = stdout(&output);
            assert!(output.status.success(), "{}", stderr(&output));
            assert!(answer.contains(&expected(sets, true)), "{sets}: {answer}");
        }
    }
    let ignored = run(&[], Some("100"));
    assert!(stdout(&ignored).contains(&expected(of_image, false)));
    let error = stderr(&ignored);
    assert!(
        error
            .contains("MANYTALK_METHOD_CACHE_SETS ignored: `100` is not a power of two between 64"),
        "{error}"
    );
    let refused = run(&["--method-cache-sets", "100"], None);
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains("between 64 and 65536"));
    let _ = std::fs::remove_dir_all(&dir);
}
