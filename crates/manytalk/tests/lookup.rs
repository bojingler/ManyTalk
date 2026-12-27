//! The image and corpus lookup order of `manytalk run`, `test` and `serve` (ADR-021 G.1; slice
//! WS-H1.1) on the built binary over scratch layouts: `--image`, then `$MANYTALK_IMAGE`, then
//! `build/kernel.mtimage` in the working directory, then `kernel.mtimage` **next to the
//! executable** — the release archive's layout, `manytalk` and `kernel.mtimage` side by side —;
//! and, when no image exists anywhere, the default image built into the working directory from
//! `corpus/` there or next to the executable. The binary is copied into the layouts so that "next
//! to the executable" means the copy's directory, never `target/`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manytalk-lookup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A copy of the built binary at `dir/manytalk` (`manytalk.exe` on Windows, ADR-024 B.14), the
/// directory created.
fn install_binary(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let exe = dir.join(format!("manytalk{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_manytalk"), &exe).unwrap();
    exe
}

/// `corpus/` in `cwd` as the program shows it that runs there: under the name that the system gives it
/// for its working directory. On Unix no link is left in that name; on Windows it is the path that the
/// program was started in, without the prefix that `canonicalize` puts before it.
fn shown_corpus(cwd: &Path) -> PathBuf {
    let cwd = if cfg!(windows) {
        std::path::absolute(cwd).unwrap()
    } else {
        cwd.canonicalize().unwrap()
    };
    cwd.join("corpus")
}

/// Runs `args` with the binary at `exe` from the working directory `cwd`; `MANYTALK_IMAGE` is
/// removed from the environment unless `image_env` sets it.
fn run_in(exe: &Path, cwd: &Path, image_env: Option<&Path>, args: &[&str]) -> Output {
    let mut command = common::command_at(exe);
    command
        .args(args)
        .current_dir(cwd)
        .env_remove("MANYTALK_IMAGE");
    if let Some(path) = image_env {
        command.env("MANYTALK_IMAGE", path);
    }
    let output = command.output().expect("the manytalk binary runs");
    assert!(
        !stderr(&output).contains("panicked"),
        "{args:?}: {}",
        stderr(&output)
    );
    output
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
fn the_image_is_found_by_flag_then_environment_then_working_directory_then_next_to_the_executable()
{
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let root = scratch("order");
    // The archive's layout (ADR-021 G.1): `manytalk` and `kernel.mtimage` side by side.
    let archive = root.join("archive");
    let exe = install_binary(&archive);
    let image = archive.join("kernel.mtimage");
    if !common::kernel_from_check(&image) {
        let built = common::manytalk_command()
            .args([
                "build",
                corpus.to_str().unwrap(),
                "-o",
                image.to_str().unwrap(),
            ])
            .output()
            .expect("the manytalk binary runs");
        assert!(built.status.success(), "{}", stderr(&built));
    }
    // An unrelated working directory: no `build/`, no `corpus/`.
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();

    // 4. Next to the executable, last: no `--image`, no `$MANYTALK_IMAGE`, no
    //    `build/kernel.mtimage` in the working directory — from an unrelated directory and from
    //    the archive's own (which has `kernel.mtimage` but no `build/`); nothing is built.
    for cwd in [&elsewhere, &archive] {
        let output = run_in(&exe, cwd, None, &["run", "--eval", "3 + 4"]);
        assert_eq!(stdout(&output), "7\n", "{}", stderr(&output));
        assert_eq!(stderr(&output), "", "nothing built, nothing warned about");
        assert!(
            !cwd.join("build").exists(),
            "the lookup must not build an image while one is next to the executable"
        );
    }
    // `test` and `serve` share the lookup (`ensure_image`): `test` with a filter, from elsewhere.
    let output = run_in(
        &exe,
        &elsewhere,
        None,
        &["test", "--filter", "Example07ValueVersions"],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("1 passed"), "{}", stdout(&output));
    assert!(!stderr(&output).contains("building"), "{}", stderr(&output));

    // 3. `build/kernel.mtimage` in the working directory comes before the executable's: a file
    //    there that is no image is what the command opens, and fails on.
    let with_build = root.join("with-build");
    std::fs::create_dir_all(with_build.join("build")).unwrap();
    std::fs::write(
        with_build.join("build/kernel.mtimage"),
        b"this is not an image at all, not even close",
    )
    .unwrap();
    let output = run_in(&exe, &with_build, None, &["run", "--eval", "3 + 4"]);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("build/kernel.mtimage"),
        "{}",
        stderr(&output)
    );

    //    A stale image there — of image format 3, an older checkout's, or of this format with
    //    runtime layout 15, TESSERA's before 0.11, or with another bytecode version — is refused with
    //    the remedy, the message naming it and the executable's image it was taken over; nothing is
    //    rebuilt (ADR-039 G, slice WS-S1; ADR-023 G.8).
    let stale = root.join("stale");
    std::fs::create_dir_all(stale.join("build")).unwrap();
    let fresh = std::fs::read(&image).unwrap();
    // The words of the format and of the bytecode version, and the low sixteen bits of the flags.
    for (at, number, says) in [
        (8, 3, "unsupported image format version 3"),
        (64, 15, "unsupported runtime layout version 15"),
        (16, 3, "unsupported bytecode version 3"),
    ] {
        let mut bytes = fresh.clone();
        bytes[at..at + 2].copy_from_slice(&u16::to_le_bytes(number));
        std::fs::write(stale.join("build/kernel.mtimage"), &bytes).unwrap();
        for args in [
            &["run", "--eval", "3 + 4"][..],
            &["test", "--filter", "Example07ValueVersions"],
            &["serve", "--port", "0"],
            &["mcp", "--list-tools"],
        ] {
            let output = run_in(&exe, &stale, None, args);
            assert_eq!(output.status.code(), Some(1), "{args:?}");
            let err = stderr(&output);
            for part in [
                &*format!("build/kernel.mtimage: {says}"),
                "rebuild it with `manytalk build` (or `build --project`)",
                "the working directory's image takes precedence over ",
                "kernel.mtimage: rebuild or remove it",
            ] {
                assert!(err.contains(part), "{args:?}: {part}: {err}");
            }
        }
        assert_eq!(
            std::fs::read(stale.join("build/kernel.mtimage")).unwrap(),
            bytes,
            "never rebuilt behind the user's back"
        );
    }

    // 2. `$MANYTALK_IMAGE` comes before the working directory: a binary alone in its directory,
    //    the working directory's `build/kernel.mtimage` garbage, the variable naming the real
    //    image.
    let alone = install_binary(&root.join("alone"));
    let output = run_in(
        &alone,
        &with_build,
        Some(&image),
        &["run", "--eval", "3 + 4"],
    );
    assert_eq!(stdout(&output), "7\n", "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    //    A value that names no file is an error, not a fall-through to the next place.
    let output = run_in(
        &exe,
        &elsewhere,
        Some(Path::new("/nonexistent/k.mtimage")),
        &["run", "--eval", "3 + 4"],
    );
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let err = stderr(&output);
    assert!(err.contains("MANYTALK_IMAGE"), "{err}");
    assert!(err.contains("/nonexistent/k.mtimage"), "{err}");
    assert!(err.contains("does not exist"), "{err}");
    //    An empty value is as good as none.
    let output = run_in(
        &exe,
        &elsewhere,
        Some(Path::new("")),
        &["run", "--eval", "3 + 4"],
    );
    assert_eq!(stdout(&output), "7\n", "{}", stderr(&output));

    // 1. `--image` comes first: a nonexistent `--image` fails although the variable names an
    //    image, the working directory has a `build/kernel.mtimage` and the executable has one
    //    beside it.
    let output = run_in(
        &exe,
        &with_build,
        Some(&image),
        &[
            "run",
            "--eval",
            "3 + 4",
            "--image",
            "/nonexistent/k.mtimage",
        ],
    );
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("/nonexistent/k.mtimage does not exist"),
        "{}",
        stderr(&output)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[cfg_attr(
    all(windows, feature = "zeroed-semispaces"),
    ignore = "zeroed-semispaces: the default ceiling's refused commit notes it (ADR-032 E.9)"
)]
fn the_corpus_next_to_the_executable_builds_the_default_image_into_the_working_directory() {
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let root = scratch("corpus");
    // A binary with `corpus/` beside it and no image anywhere: the archive after its
    // `kernel.mtimage` was deleted.
    let bundle = root.join("bundle");
    let exe = install_binary(&bundle);
    copy_dir(&corpus, &bundle.join("corpus"));
    let cwd = root.join("cwd");
    std::fs::create_dir_all(&cwd).unwrap();
    let output = run_in(&exe, &cwd, None, &["run", "--eval", "3 + 4"]);
    assert_eq!(stdout(&output), "7\n", "{}", stderr(&output));
    let err = stderr(&output);
    assert!(
        err.contains("build/kernel.mtimage does not exist; building it from"),
        "{err}"
    );
    // The corpus's path as the platform shows it: on Windows the canonical directory of the
    // executable ends `bundle\corpus` (ADR-024 C.1).
    assert!(
        err.contains(&format!("bundle{}corpus/", std::path::MAIN_SEPARATOR)),
        "the corpus next to the executable: {err}"
    );
    assert!(
        cwd.join("build/kernel.mtimage").is_file(),
        "the default image is built into the working directory, which is the user's"
    );
    assert!(!bundle.join("build").exists());
    // The second run finds it in the working directory and builds nothing.
    let output = run_in(&exe, &cwd, None, &["run", "--eval", "3 + 4"]);
    assert_eq!(stdout(&output), "7\n", "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    // `corpus/` in the working directory comes before the executable's: a working directory
    // whose `corpus/` does not compile fails the build instead of falling through to the bundle.
    let bad = root.join("bad-corpus");
    std::fs::create_dir_all(bad.join("corpus/Kernel-Objects")).unwrap();
    std::fs::write(
        bad.join("corpus/Kernel-Objects/package.st"),
        "Package { #name : #'Kernel-Objects' }\n",
    )
    .unwrap();
    std::fs::copy(
        corpus.join("Kernel-Objects/runtime-layout.st"),
        bad.join("corpus/Kernel-Objects/runtime-layout.st"),
    )
    .unwrap();
    std::fs::write(
        bad.join("corpus/Kernel-Objects/Object.class.st"),
        "Class {\n\t#name : #Object,\n\t#superclass : #nil,\n\t#category : 'Kernel-Objects'\n}\n\nObject >> broken [ ^ zork ]\n",
    )
    .unwrap();
    let output = run_in(&exe, &bad, None, &["run", "--eval", "3 + 4"]);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("building it from corpus/"),
        "{}",
        stderr(&output)
    );
    assert!(!bad.join("build/kernel.mtimage").exists());
    // Nothing anywhere: a binary alone and an empty working directory; the error names every
    // place and the way out.
    let alone = install_binary(&root.join("alone"));
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let output = run_in(&alone, &empty, None, &["run", "--eval", "3 + 4"]);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let err = stderr(&output);
    assert!(err.contains("no image"), "{err}");
    assert!(err.contains("MANYTALK_IMAGE"), "{err}");
    assert!(err.contains("next to the executable"), "{err}");
    assert!(err.contains("--image"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

/// ADR-005's note on runtime layout 16: a `corpus/` of another version in the working directory is
/// what every command that builds a kernel takes first, and what `verify` compares with. Each refuses
/// it with the folder, both numbers and the way out, and writes no image: without the check it
/// compiles, and the image reads slots that have another meaning now. An application project over
/// such a kernel is refused as the kernel is. The commands that only read sources go on.
#[test]
fn a_corpus_of_another_runtime_layout_is_built_by_no_command() {
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let root = scratch("layout");
    // A binary alone, with no corpus beside it to name.
    let exe = install_binary(&root.join("bin"));
    for (name, number, says) in [
        (
            "none",
            None,
            "name no runtime layout, so they are older than layout 16",
        ),
        ("fourteen", Some(14), "are written for runtime layout 14"),
    ] {
        // As a user of 0.10 has it: its corpus/ and a small project of their own side by side.
        let cwd = root.join(name);
        copy_dir(&corpus, &cwd.join("corpus"));
        copy_dir(&corpus.join("../examples/shapes/src"), &cwd.join("app/src"));
        std::fs::write(cwd.join("app/project.st"), "Project { #name : 'App' }\n").unwrap();
        let layout = cwd.join("corpus/Kernel-Objects/runtime-layout.st");
        match number {
            None => std::fs::remove_file(&layout).unwrap(),
            Some(n) => {
                std::fs::write(&layout, format!("RuntimeLayout {{ #version : {n} }}\n")).unwrap();
            }
        }
        let folder = shown_corpus(&cwd);
        for args in [
            &["build", "corpus", "-o", "new.mtimage"][..],
            &["build", "corpus", "app/src", "-o", "new.mtimage"],
            &["verify", "corpus", "any.mtimage"],
            &["run", "--eval", "3 + 4"],
            &["test", "--filter", "Example07ValueVersions"],
            &["serve", "--port", "0"],
            &["mcp", "--list-tools"],
            &["build", "--project", "app"],
            &["build", "--project", "app", "--kernel", "corpus"],
            &["verify", "--project", "app"],
            &["run", "--project", "app", "--eval", "3 + 4"],
            &["test", "--project", "app"],
            &["serve", "--project", "app", "--port", "0"],
            &["mcp", "--project", "app", "--list-tools"],
        ] {
            std::fs::write(cwd.join("any.mtimage"), b"not read").unwrap();
            let output = run_in(&exe, &cwd, None, args);
            let err = stderr(&output);
            assert_eq!(output.status.code(), Some(1), "{name}, {args:?}: {err}");
            for part in [
                &*format!("manytalk {}: the kernel's sources in ", args[0]),
                &*folder.display().to_string(),
                "belong to another version of ManyTalk",
                says,
                &*format!(
                    "this binary has runtime layout {}",
                    mt_core::layout::RUNTIME_LAYOUT_VERSION
                ),
                "take the corpus/ that came with this binary",
                "`--kernel path/to/corpus`",
            ] {
                assert!(err.contains(part), "{name}, {args:?}: {part}: {err}");
            }
            assert!(!err.contains(" away"), "{name}, {args:?}: {err}");
            for image in [
                "new.mtimage",
                "build/kernel.mtimage",
                "app/build/App.mtimage",
            ] {
                assert!(!cwd.join(image).exists(), "{name}, {args:?}: {image}");
            }
        }
        // The command to run instead is the refused one with the right corpus in the old one's
        // place: the same image, and the other roots with it.
        for (args, line) in [
            (
                &["build", "corpus", "app/src", "-o", "new.mtimage"][..],
                "`manytalk build path/to/corpus app/src -o new.mtimage`",
            ),
            (
                &["verify", "corpus", "any.mtimage"],
                "`manytalk verify path/to/corpus any.mtimage`",
            ),
            (
                &["run", "--eval", "3 + 4"],
                "`manytalk build path/to/corpus -o build/kernel.mtimage`",
            ),
        ] {
            let err = stderr(&run_in(&exe, &cwd, None, args));
            assert!(err.contains(line), "{args:?}: {line}: {err}");
        }
        for args in [
            &["inspect", "corpus"][..],
            &["convert", "corpus"],
            &["lint", "--project", "app"],
        ] {
            let output = run_in(&exe, &cwd, None, args);
            assert!(
                output.status.success(),
                "{name}, {args:?}: {}{}",
                stdout(&output),
                stderr(&output)
            );
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// What the refusal of an old `corpus/` tells its reader to do works when pasted: the command between
/// its backquotes, given to a shell as it stands, and the `--kernel` it names, both with a space in
/// the path; and moving the folder away, which the message offers where the command searched for the
/// kernel and not where the command line named it. After each of them `run` answers.
#[cfg(unix)]
#[test]
fn the_way_out_of_an_old_corpus_works_as_the_message_has_it() {
    let corpus = corpus_dir();
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let root = scratch("way-out");
    // The archive's layout without its image, in a folder whose name has a space.
    let bundle = root.join("many talk");
    let exe = install_binary(&bundle);
    copy_dir(&corpus, &bundle.join("corpus"));
    let own = bundle.canonicalize().unwrap().join("corpus");
    let old_corpus = |cwd: &Path| {
        std::fs::create_dir_all(cwd.join("corpus/Kernel-Objects")).unwrap();
        std::fs::write(
            cwd.join("corpus/Kernel-Objects/package.st"),
            "Package { #name : #'Kernel-Objects' }\n",
        )
        .unwrap();
        // By this file a directory is known as a kernel's (`project::is_kernel`).
        std::fs::write(cwd.join("corpus/Kernel-Objects/Object.class.st"), "").unwrap();
    };
    let refused_for = |cwd: &Path, image: Option<&Path>, args: &[&str], why: &str| {
        let output = run_in(&exe, cwd, image, args);
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {err}");
        assert!(err.contains(why), "{args:?}: {why}: {err}");
        err
    };
    let refused =
        |cwd: &Path, args: &[&str]| refused_for(cwd, None, args, "belong to another version");
    // What stands between two backquotes and begins with `start`.
    let quoted = |err: &str, start: &str| {
        err.split('`')
            .find(|part| part.starts_with(start))
            .unwrap_or_else(|| panic!("no {start}: {err}"))
            .to_string()
    };
    let paste = |cwd: &Path, line: &str| {
        let path = format!("{}:/usr/bin:/bin", bundle.display());
        let output = common::command_at("/bin/sh")
            .args(["-c", line])
            .current_dir(cwd)
            .env("PATH", path)
            .env_remove("MANYTALK_IMAGE")
            .output()
            .unwrap();
        assert!(output.status.success(), "{line}: {}", stderr(&output));
        stdout(&output)
    };
    let run = &["run", "--eval", "3 + 4"][..];

    // The build, pasted; then the command that was refused.
    let cwd = root.join("build it");
    old_corpus(&cwd);
    let err = refused(&cwd, run);
    let line = quoted(&err, "manytalk build ");
    assert!(line.contains(&*own.display().to_string()), "{line}");
    paste(&cwd, &line);
    assert_eq!(stdout(&run_in(&exe, &cwd, None, run)), "7\n");
    let mut old_image = std::fs::read(cwd.join("build/kernel.mtimage")).unwrap();
    old_image[64] = 15; // the runtime layout, in the flags' low bits

    // An old image that $MANYTALK_IMAGE names, beside an old corpus/: the refusal says where the
    // name comes from, and its command writes there, so that the same command runs afterwards.
    let cwd = root.join("my image");
    old_corpus(&cwd);
    let mine = cwd.join("mine.mtimage");
    std::fs::write(&mine, &old_image).unwrap();
    let why = format!(
        "$MANYTALK_IMAGE names {}: unsupported runtime layout version 15",
        mine.display()
    );
    let err = refused_for(&cwd, Some(&mine), run, &why);
    paste(&cwd, &quoted(&err, "manytalk build '"));
    assert_eq!(stdout(&run_in(&exe, &cwd, Some(&mine), run)), "7\n");
    // The same by --image, and by the way over the old corpus/, whose refusal repeats the -o.
    std::fs::write(&mine, &old_image).unwrap();
    let named = &["run", "--image", "mine.mtimage", "--eval", "3 + 4"][..];
    let err = refused_for(&cwd, None, named, "run: mine.mtimage: unsupported runtime");
    assert!(quoted(&err, "manytalk build '").ends_with(" -o mine.mtimage"));
    let err = refused(&cwd, &["build", "corpus", "-o", "mine.mtimage"]);
    paste(&cwd, &quoted(&err, "manytalk build "));
    assert_eq!(stdout(&run_in(&exe, &cwd, None, named)), "7\n");
    // The archive's own image is not written to: the command builds the working directory's, which
    // comes first where the image was searched, and there is none where it was named.
    let archives = bundle.join("kernel.mtimage");
    std::fs::write(&archives, &old_image).unwrap();
    let unsupported = "kernel.mtimage: unsupported runtime layout version 15";
    let err = refused_for(&cwd, None, run, unsupported);
    let line = quoted(&err, "manytalk build '");
    assert!(line.ends_with(" -o build/kernel.mtimage"), "{line}");
    let err = refused_for(&cwd, Some(&archives), run, unsupported);
    assert!(!err.contains(" -o "), "{err}");
    std::fs::remove_file(&archives).unwrap();

    // A project, with the option added to the command that was refused; then without it.
    let cwd = root.join("project");
    old_corpus(&cwd);
    copy_dir(&corpus.join("../examples/shapes/src"), &cwd.join("app/src"));
    std::fs::write(cwd.join("app/project.st"), "Project { #name : 'App' }\n").unwrap();
    let project = &["run", "--project", "app", "--eval", "3 + 4"][..];
    let err = refused(&cwd, project);
    assert!(
        err.contains("/corpus away, and this command finds"),
        "{err}"
    );
    let kernel = quoted(&err, "--kernel ");
    let line = format!("manytalk run --project app {kernel} --eval '3 + 4'");
    assert_eq!(paste(&cwd, &line), "7\n");

    // The folder moved away: offered where the command searched, and true there.
    for named in [
        &["build", "corpus", "-o", "new.mtimage"][..],
        &["build", "--project", "app", "--kernel", "corpus"],
    ] {
        let err = refused(&cwd, named);
        assert!(!err.contains(" away"), "{named:?}: {err}");
    }
    let err = refused(&cwd, run);
    assert!(
        err.contains("/corpus away, and this command finds"),
        "{err}"
    );
    std::fs::rename(cwd.join("corpus"), cwd.join("old corpus")).unwrap();
    for args in [run, project] {
        let output = run_in(&exe, &cwd, None, args);
        assert_eq!(stdout(&output), "7\n", "{args:?}: {}", stderr(&output));
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The commands in a refusal name the paths that are meant: `sh` gets them as they are printed and
/// finds a stand-in for `manytalk`, which answers its arguments, and these are compared byte for byte.
#[cfg(unix)]
#[test]
fn the_paths_in_a_refusals_commands_arrive_as_they_are() {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    let layout = corpus_dir().join("Kernel-Objects/runtime-layout.st");
    if !layout.is_file() {
        println!("skipped: no corpus directory");
        return;
    }
    let root = scratch("arguments");
    let kernel = |dir: &Path| {
        let package = dir.join("corpus/Kernel-Objects");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(
            package.join("package.st"),
            "Package { #name : #'Kernel-Objects' }\n",
        )
        .unwrap();
        std::fs::write(package.join("Object.class.st"), "").unwrap();
        package
    };
    // This binary's own corpus, as far as the refusal reads it, and an old one in the working
    // directory beside a project.
    let bundle = root.join(r#"it's $5 "a\b" `c` -d"#);
    let exe = install_binary(&bundle);
    std::fs::copy(&layout, kernel(&bundle).join("runtime-layout.st")).unwrap();
    let own = bundle.canonicalize().unwrap().join("corpus");
    let cwd = root.join("work");
    kernel(&cwd);
    std::fs::create_dir_all(cwd.join("app/src")).unwrap();
    std::fs::write(cwd.join("app/project.st"), "Project { #name : 'App' }\n").unwrap();
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let stand_in = bin.join("manytalk");
    std::fs::write(&stand_in, "#!/bin/sh\nprintf '%s\\0' \"$@\"\n").unwrap();
    std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o755)).unwrap();

    let refusal = |args: &[&str]| {
        let output = run_in(&exe, &cwd, None, args);
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {err}");
        err
    };
    // The text of `err` after `before` and up to the last `after`.
    let between = |err: &str, before: &str, after: &str| {
        let start = err
            .find(before)
            .unwrap_or_else(|| panic!("{before}: {err}"))
            + before.len();
        let end = err.rfind(after).unwrap_or_else(|| panic!("{after}: {err}"));
        err[start..end].to_string()
    };
    let arrives = |line: &str, arguments: &[&[u8]]| {
        let output = common::command_at("/bin/sh")
            .args(["-c", line])
            .current_dir(&cwd)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .output()
            .unwrap();
        assert!(output.status.success(), "{line}: {}", stderr(&output));
        let mut expected = arguments.join(&0);
        expected.push(0);
        assert_eq!(
            output.stdout.escape_ascii().to_string(),
            expected.escape_ascii().to_string(),
            "{line}"
        );
    };
    let own = own.as_os_str().as_bytes();
    for name in [
        "plain.mtimage",
        "my image",
        "price $5/a.mtimage",
        "back`quote`",
        "say \"x\"",
        "it's",
        r"back\slash",
        r"at the end\",
        "-leading",
        "~",
        "a;b&c|d>e",
        "*?[a-z]",
    ] {
        let err = refusal(&["build", "corpus", "-o", name]);
        let line = between(&err, "own: `", "`, or with `--project`");
        // A path that begins like an option is named from the working directory.
        let named = if name.starts_with('-') {
            format!("./{name}")
        } else {
            name.to_string()
        };
        arrives(&line, &[b"build", own, b"-o", named.as_bytes()]);
    }
    let err = refusal(&["build", "--project", "app"]);
    let kernel = between(&err, "own: add `", "`; or move ");
    let line = format!("manytalk build --project app {kernel}");
    arrives(&line, &[b"build", b"--project", b"app", b"--kernel", own]);

    // No command where a path has a character that the terminal takes for itself.
    let err = refusal(&["build", "corpus", "-o", "a\tb"]);
    assert!(
        err.contains("own: manytalk build with ") && err.contains("not a command to paste"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
