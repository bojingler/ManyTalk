//! `manytalk new <path>`: the folder of a new application project (ADR-035 B.2), so that nobody
//! has to write a project's first files by hand.
//!
//! The folder holds what a project needs to be opened, edited, run and tested at once: `project.st`, the
//! sources root `src/` with a package of the project's name and a package for its tests, which requires
//! the first one and `SUnit`, and a `.gitignore` for `build/`. The project's name is the last part of the
//! path with its first letter in upper case (`bank` gives `Bank`). It names the first package too, so it
//! follows the rule of a package's directory (`mt_net::sources::is_package_name`) and that of
//! `project.st`, and it is no name that the kernel's packages have. `#run` of the new `project.st` is an
//! expression that works without any class ([`RUNS`]), for the folder has none.
//!
//! The command writes into a folder that it makes, or into an empty one, never over a file
//! (`create_new`), and removes what it made when a step fails. Everything it checks, it checks before it
//! writes.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Help of `manytalk new`.
pub const NEW_USAGE: &str = "\
Usage: manytalk new <path>

Makes the folder <path> for a program of your own, an application project, and says how to open,
run and test it. The project has the name of the folder, with its first letter in upper case. For
`manytalk new bank` the folder holds:

  project.st                    names the project, Bank, and the folder of its sources, and has the
                                expression that manytalk run evaluates: 3 + 4, until you write yours
  src/Bank/package.st           the package Bank, for the program's classes
  src/Bank-Tests/package.st     the package Bank-Tests, for its tests
  .gitignore                    leaves build/, which every start makes anew, out of version control

The folder that <path> lies in must exist. A folder that has something in it is refused, and no file
is ever overwritten.
";

/// The project's sources root.
const SOURCES: &str = "src";

/// What the new project runs, until somebody writes what their program runs: the first expression of the
/// first step of Learn.
const RUNS: &str = "3 + 4";

/// The most characters that a project's name has. The name is a part of others that the file system bounds
/// at 255, and some at 143: the package of the tests, and the image with its temporary file
/// (`.<name>.mtimage.writing-<pid>-<n>`, `crate::build`).
const LONGEST_NAME: usize = 100;

/// The kernel's packages whose names do not begin with `Kernel-`, as `PackageManager class >>
/// isKernelPackage:` has them, for a program that finds no corpus beside it.
const KERNEL_PACKAGES: [&str; 2] = ["System", "SUnit"];

/// Parses the arguments after `new`: the path, or `None` for the command's help.
pub fn parse(args: &[&String]) -> Result<Option<PathBuf>, String> {
    let mut path = None;
    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            flag if flag.starts_with('-') => return Err(format!("unknown new option `{flag}`")),
            _ if path.is_some() => {
                return Err(format!(
                    "`new` makes one folder, and `{arg}` is one more: put a path with spaces in quotes"
                ));
            }
            _ => path = Some(PathBuf::from(arg.as_str())),
        }
    }
    match path {
        Some(path) if !path.as_os_str().is_empty() => Ok(Some(path)),
        _ => Err("`new` needs the folder to make: `manytalk new bank`".to_string()),
    }
}

/// Runs `manytalk new <path>`: three lines on standard output, or why nothing was made.
pub fn execute(path: &Path) -> ExitCode {
    let kernel = crate::project::default_kernel()
        .ok()
        .and_then(|(corpus, _)| mt_syntax::tonel::package_names(&corpus).ok())
        .unwrap_or_default();
    match make(path, &kernel) {
        Ok(name) => {
            let program = std::env::args().next().unwrap_or_default();
            out!("{}", next_steps(path, &name, &program, cfg!(windows)));
            ExitCode::SUCCESS
        }
        Err(why) => {
            errln!("manytalk new: {why}");
            ExitCode::from(1)
        }
    }
}

/// What the command says at its end: what it made, and the three commands to go on with, for the shell
/// that the program was started from, with the program's name as it was typed there.
fn next_steps(path: &Path, name: &str, program: &str, windows: bool) -> String {
    let program = match program {
        "" => "manytalk".to_string(),
        program => {
            let quoted = shell_word(program, windows);
            // PowerShell runs a quoted path only after its call operator.
            if windows && quoted != program {
                format!("& {quoted}")
            } else {
                quoted
            }
        }
    };
    let folder = shell_word(&path.to_string_lossy(), windows);
    format!(
        "Made {}: the project {name}, with the packages {name} and {name}-Tests.\n\
         To write in it:  {program} serve --project {folder} --open\n\
         To run it:       {program} run --project {folder}\n\
         To test it:      {program} test --project {folder}\n",
        path.display()
    )
}

/// `word` as one word of the shell's: as it is where the shell reads it so, else in the shell's quotes
/// (POSIX shells and PowerShell; the Windows Command Prompt reads double quotes alike).
fn shell_word(word: &str, windows: bool) -> String {
    let plain = |c: char| {
        c.is_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '/' | '+' | ',' | '@' | '%')
                && !(windows && matches!(c, ',' | '@' | '%'))
            || windows && matches!(c, '\\' | ':')
    };
    if !word.is_empty() && word.chars().all(plain) {
        word.to_string()
    } else if windows {
        format!("\"{word}\"")
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// Makes the project's folder at `path` and answers the project's name; `kernel` has the names of the
/// kernel's packages. An error says why, and nothing is left of what was begun.
fn make(path: &Path, kernel: &[String]) -> Result<String, String> {
    // Without a `/` at its end, which would ask for what a link leads to and not for the link.
    let path: &Path = &path.components().collect::<PathBuf>();
    let name = project_name(path, kernel)?;
    let exists = match fs::symlink_metadata(path) {
        Ok(entry) if entry.is_symlink() && !path.exists() => {
            return Err(format!(
                "{} is a link to something that is not there: nothing was made",
                path.display()
            ));
        }
        Ok(_) if !path.is_dir() => {
            return Err(format!(
                "{} is there already, and it is no folder: nothing was made",
                path.display()
            ));
        }
        Ok(_) => {
            let mut entries = fs::read_dir(path)
                .map_err(|error| format!("cannot look into {}: {error}", path.display()))?;
            if entries.next().is_some() {
                return Err(format!(
                    "{} is there already and has something in it: nothing was made. Name a new folder, or an empty one",
                    path.display()
                ));
            }
            true
        }
        Err(_) => {
            let parent = match path.parent() {
                Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
                Some(parent) => parent,
                None => path,
            };
            if !parent.is_dir() {
                return Err(format!(
                    "there is no folder {} to make {} in: nothing was made",
                    parent.display(),
                    path.display()
                ));
            }
            false
        }
    };
    let mut made = Made::default();
    let result = write_all(path, &name, exists, &mut made);
    if let Err(why) = result {
        let left = made.undo();
        return Err(if left.is_empty() {
            format!("{why}: nothing was made")
        } else {
            let left: Vec<String> = left.iter().map(|p| p.display().to_string()).collect();
            format!(
                "{why}. What had been made could not be removed: {}",
                left.join(", ")
            )
        });
    }
    Ok(name)
}

/// The project's name for the folder `path`, or why it cannot have one.
fn project_name(path: &Path, kernel: &[String]) -> Result<String, String> {
    // `.` and `bank/..` have no last part of their own.
    let named = match path.file_name() {
        Some(_) => path.to_path_buf(),
        None => path
            .canonicalize()
            .map_err(|error| format!("cannot find {}: {error}", path.display()))?,
    };
    let last = named
        .file_name()
        .ok_or_else(|| format!("{} has no name for a project", path.display()))?
        .to_string_lossy()
        .into_owned();
    let mut name = last.clone();
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let refused = |why: &str| {
        Err(format!(
            "`{last}` cannot name a project and its package: {why}. Choose another name for the folder"
        ))
    };
    if !mt_net::sources::is_package_name(&name) {
        return refused(
            "a package's name has the letters A to Z, digits, `-` and `_`, and does not begin with `-`",
        );
    }
    if name.len() > LONGEST_NAME {
        return refused(&format!(
            "it has {} characters, and {LONGEST_NAME} are the most",
            name.len()
        ));
    }
    if mt_syntax::tonel::parse_project(&path.join("project.st"), &project_text(&name)).is_err() {
        return refused(
            "it names the image's file too, so it begins with a letter or a digit and is no name that Windows keeps for a device, as CON and NUL",
        );
    }
    let tests = format!("{name}-Tests");
    let mut own = kernel.iter().map(String::as_str).chain(KERNEL_PACKAGES);
    if let Some(taken) =
        own.find(|k| k.eq_ignore_ascii_case(&name) || k.eq_ignore_ascii_case(&tests))
    {
        return refused(&format!("ManyTalk has a package `{taken}` itself"));
    }
    // The image takes no class into such a package (`PackageManager class >> isKernelPackage:`).
    if name.starts_with("Kernel-") || tests.starts_with("Kernel-") {
        return refused(
            "names that begin with `Kernel-` are for ManyTalk's own packages, into which it takes no class of yours",
        );
    }
    Ok(name)
}

/// Writes the folder at `path`, which `exists` and is empty or is not there, noting in `made` what
/// it makes.
fn write_all(path: &Path, name: &str, exists: bool, made: &mut Made) -> Result<(), String> {
    if !exists {
        made.directory(path)?;
    }
    let sources = path.join(SOURCES);
    made.directory(&sources)?;
    let tests = format!("{name}-Tests");
    for (package, comment, requires) in [
        (
            name,
            format!("The classes of {name}."),
            "#'Kernel-Objects'".to_string(),
        ),
        (
            tests.as_str(),
            format!("The tests of {name}."),
            format!("{}, #SUnit", symbol(name)),
        ),
    ] {
        let directory = sources.join(package);
        made.directory(&directory)?;
        made.file(
            &directory.join("package.st"),
            &format!(
                "\"{comment}\"\nPackage {{\n\t#name : {},\n\t#requires : [ {requires} ]\n}}\n",
                symbol(package)
            ),
        )?;
    }
    made.file(&path.join(".gitignore"), "build/\n")?;
    // Last, for this file makes the folder a project.
    made.file(&path.join("project.st"), &project_text(name))
}

/// The text of `project.st`.
fn project_text(name: &str) -> String {
    format!(
        "\"{name}, an application project. manytalk run evaluates what #run says.\"\nProject {{\n\t#name : '{name}',\n\t#sources : '{SOURCES}',\n\t#run : '{RUNS}'\n}}\n"
    )
}

/// `name`, a package's, as a literal Symbol, as the browser writes it into a package's file.
fn symbol(name: &str) -> String {
    if name.contains('-') {
        format!("#'{name}'")
    } else {
        format!("#{name}")
    }
}

/// What a run of the command has made, oldest first, so that a failure can take it back.
#[derive(Default)]
struct Made {
    /// The directories and the files, `true` for a directory.
    paths: Vec<(PathBuf, bool)>,
}

impl Made {
    /// Makes the directory `path`, which must not be there.
    fn directory(&mut self, path: &Path) -> Result<(), String> {
        fs::create_dir(path).map_err(|error| format!("cannot make {}: {error}", path.display()))?;
        self.paths.push((path.to_path_buf(), true));
        Ok(())
    }

    /// Makes the file `path`, which must not be there, with `text`.
    fn file(&mut self, path: &Path, text: &str) -> Result<(), String> {
        let failed = |error| format!("cannot write {}: {error}", path.display());
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(failed)?;
        self.paths.push((path.to_path_buf(), false));
        file.write_all(text.as_bytes()).map_err(failed)
    }

    /// Removes what was made, the newest first: its own files, and its directories where nobody has put
    /// anything else meanwhile. Answers what it could not remove.
    fn undo(self) -> Vec<PathBuf> {
        let mut left = Vec::new();
        for (path, directory) in self.paths.into_iter().rev() {
            let removed = if directory {
                fs::remove_dir(&path)
            } else {
                fs::remove_file(&path)
            };
            if removed.is_err() {
                left.push(path);
            }
        }
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch directory of the test's own, removed at its end.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir =
                std::env::temp_dir().join(format!("manytalk-new-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        fn entries(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn kernel() -> Vec<String> {
        ["Kernel-Objects", "Kernel-Tests", "System", "SUnit"]
            .map(str::to_string)
            .to_vec()
    }

    #[test]
    fn a_new_folder_is_a_project_with_two_packages() {
        let scratch = Scratch::new("project");
        // A path with a space and an umlaut in it; the project's name is of the last part alone.
        let parent = scratch.0.join("Eigene Übungen");
        fs::create_dir(&parent).unwrap();
        for (folder, expected) in [
            ("bank", "Bank"),
            ("my-shop_2", "My-shop_2"),
            ("Till", "Till"),
        ] {
            let path = parent.join(folder);
            assert_eq!(make(&path, &kernel()), Ok(expected.to_string()));
            let project = mt_syntax::tonel::read_project(&path).unwrap();
            assert_eq!(project.name(), expected);
            let packages = mt_syntax::tonel::package_names(&project.sources_root()).unwrap();
            assert_eq!(
                packages,
                [expected.to_string(), format!("{expected}-Tests")]
            );
            assert_eq!(
                fs::read_to_string(path.join(".gitignore")).unwrap(),
                "build/\n"
            );
        }
        assert_eq!(
            fs::read_to_string(parent.join("bank/src/Bank-Tests/package.st")).unwrap(),
            "\"The tests of Bank.\"\nPackage {\n\t#name : #'Bank-Tests',\n\t#requires : [ #Bank, #SUnit ]\n}\n"
        );
    }

    #[test]
    fn a_folder_that_is_empty_is_taken_and_one_with_something_in_it_left_alone() {
        let scratch = Scratch::new("folders");
        let empty = scratch.0.join("empty");
        fs::create_dir(&empty).unwrap();
        assert_eq!(make(&empty, &[]), Ok("Empty".to_string()));

        let again = make(&empty, &[]).unwrap_err();
        assert!(
            again.contains("has something in it: nothing was made"),
            "{again}"
        );
        let file = scratch.0.join("file");
        fs::write(&file, "mine").unwrap();
        let refused = make(&file, &[]).unwrap_err();
        assert!(refused.contains("it is no folder"), "{refused}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "mine");

        let refused = make(&scratch.0.join("missing/bank"), &[]).unwrap_err();
        assert!(refused.contains("there is no folder"), "{refused}");
        assert_eq!(scratch.entries(), ["empty", "file"]);
    }

    #[test]
    fn a_name_no_package_can_have_is_refused_with_the_reason() {
        let scratch = Scratch::new("names");
        for (folder, reason) in [
            ("my bank", "letters A to Z"),
            ("übung", "letters A to Z"),
            ("bank.2", "letters A to Z"),
            ("_bank", "begins with a letter"),
            ("con", "Windows keeps for a device"),
            (
                "kernel-tools",
                "names that begin with `Kernel-` are for ManyTalk's own packages",
            ),
            (
                &"x".repeat(248),
                "it has 248 characters, and 100 are the most",
            ),
            (&"x".repeat(101), "it has 101 characters"),
            ("system", "ManyTalk has a package `System` itself"),
            ("sunit", "ManyTalk has a package `SUnit` itself"),
            // Its tests would be the kernel's.
            ("kernel", "ManyTalk has a package `Kernel-Tests` itself"),
        ] {
            let refused = make(&scratch.0.join(folder), &kernel()).unwrap_err();
            assert!(refused.contains(reason), "{folder}: {refused}");
            assert!(
                refused.starts_with(&format!("`{folder}` cannot name")),
                "{refused}"
            );
        }
        assert!(scratch.entries().is_empty());

        // The same without the kernel's corpus at hand.
        for folder in ["system", "sunit", "kernel", "kernel-tools"] {
            assert!(make(&scratch.0.join(folder), &[]).is_err(), "{folder}");
        }
        assert!(scratch.entries().is_empty());
        // The longest name, and one that only resembles the kernel's.
        for folder in [&*"x".repeat(100), "kernels", "kernel_tools"] {
            assert!(make(&scratch.0.join(folder), &kernel()).is_ok(), "{folder}");
        }
    }

    /// A link that leads nowhere is left alone, with a `/` behind it too, by which the system would make
    /// what the link names; a link to an empty folder is taken as the folder is.
    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_nowhere_is_refused() {
        let scratch = Scratch::new("links");
        let link = scratch.0.join("link");
        std::os::unix::fs::symlink(scratch.0.join("target"), &link).unwrap();
        for path in [link.clone(), scratch.0.join("link/")] {
            let refused = make(&path, &[]).unwrap_err();
            assert!(
                refused.contains("a link to something that is not there"),
                "{refused}"
            );
        }
        assert_eq!(scratch.entries(), ["link"]);

        fs::create_dir(scratch.0.join("target")).unwrap();
        assert_eq!(make(&scratch.0.join("link/"), &[]), Ok("Link".to_string()));
        assert!(scratch.0.join("target/project.st").is_file());
    }

    #[test]
    fn a_step_that_fails_leaves_nothing_behind() {
        let scratch = Scratch::new("undo");
        // As if somebody had put a file there after the look into the folder.
        let path = scratch.0.join("bank");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("project.st"), "mine").unwrap();
        let mut made = Made::default();
        let failed = write_all(&path, "Bank", true, &mut made).unwrap_err();
        assert!(failed.starts_with("cannot write "), "{failed}");
        assert_eq!(made.undo(), Vec::<PathBuf>::new());
        let left: Vec<_> = fs::read_dir(&path)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["project.st"]);
        assert_eq!(fs::read_to_string(path.join("project.st")).unwrap(), "mine");
    }

    #[test]
    fn the_next_steps_can_be_typed_as_they_stand() {
        let said = next_steps(Path::new("../bank"), "Bank", "./manytalk", false);
        assert_eq!(
            said,
            "Made ../bank: the project Bank, with the packages Bank and Bank-Tests.\n\
             To write in it:  ./manytalk serve --project ../bank --open\n\
             To run it:       ./manytalk run --project ../bank\n\
             To test it:      ./manytalk test --project ../bank\n"
        );
        for (word, posix, windows) in [
            ("bank", "bank", "bank"),
            ("Übungen/bank", "Übungen/bank", "Übungen/bank"),
            (r"C:\Übungen\bank", r"'C:\Übungen\bank'", r"C:\Übungen\bank"),
            (
                "Eigene Übungen/bank",
                "'Eigene Übungen/bank'",
                "\"Eigene Übungen/bank\"",
            ),
            ("it's/bank", r"'it'\''s/bank'", "\"it's/bank\""),
            ("a$b", "'a$b'", "\"a$b\""),
        ] {
            assert_eq!(shell_word(word, false), posix);
            assert_eq!(shell_word(word, true), windows);
        }
        let said = next_steps(
            Path::new("bank"),
            "Bank",
            r"C:\Program Files\mt\manytalk.exe",
            true,
        );
        assert!(
            said.contains(
                "\nTo test it:      & \"C:\\Program Files\\mt\\manytalk.exe\" test --project bank\n"
            ),
            "{said}"
        );
    }

    #[test]
    fn the_command_takes_one_path() {
        let parse = |list: &[&str]| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            super::parse(&list.iter().collect::<Vec<_>>())
        };
        assert_eq!(parse(&["bank"]), Ok(Some(PathBuf::from("bank"))));
        assert_eq!(parse(&["bank", "--help"]), Ok(None));
        for none in [&[][..], &[""]] {
            assert!(parse(none).unwrap_err().contains("`manytalk new bank`"));
        }
        assert!(parse(&["my", "bank"]).unwrap_err().contains("in quotes"));
        assert!(
            parse(&["--here"])
                .unwrap_err()
                .contains("unknown new option")
        );
    }
}
