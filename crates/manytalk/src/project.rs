//! Application projects on the command line (ADR-035 B; the administrator's decision D119;
//! slice WS-AP1): `--project <dir>` and `--kernel <dir>` for `build`, `verify`, `test`, `run`,
//! `serve` and `lint`.
//!
//! A project is a directory with a `project.st` at its root (B.2, read by
//! [`mt_syntax::tonel::read_project`]) naming the project and its sources root (`src` by
//! default), under which each package is a directory as in `corpus/`. Its image is built from two
//! roots (B.3): the **kernel's** — `--kernel <dir>`, else the corpus `run` finds (ADR-021 G.1:
//! `corpus/` in the working directory, else next to the executable, else, since slice WS-CC3, the
//! cargo checkout's that built the executable, [`default_kernel`]) — and the project's sources
//! root, ordered together by their requirements, the kernel's packages first
//! (`mt_syntax::tonel::read_roots`); a package name or a method two roots define is an error. The
//! image goes to `<dir>/build/<name>.mtimage`. The application's packages are the package
//! directories under the sources root, read at the start (B.4): the build initialises their
//! classes in its load step, after the boot and never in it (B.7, [`crate::build`]); `serve`
//! hands their names to the image with the write grant of the sources root, to which the
//! browser's write-back is confined (B.5, `corpus/Web-Tools`); `test` runs their tests; `lint`
//! reports their findings.
//!
//! `run`, `serve` and `test` under `--project` build the image afresh before they load it — the
//! image is a build artefact of the sources (D2), and an image older than its files would show
//! the agent or the browser code the files no longer hold — with the build's messages on standard
//! error, so that standard output keeps what the command prints. The build writes the image
//! atomically ([`crate::build::write_atomically`]), so two commands building one project at once
//! each load a whole image, the same bytes. `run --build-dir <build-dir>` builds it into
//! `<build-dir>/<name>.mtimage` instead ([`ResolvedProject::image_in`]) and writes nothing under
//! `<dir>/build/`, so that processes started together on one project — the nodes of TESSERA's
//! TM3 — each build and load an image of their own (ADR-T01 F row H12, TESSERA's decision
//! T28).
//!
//! **The corpus hash of a project image** is [`mt_boot::BootPlan::corpus_hash`] over the packages
//! of both roots in their load order — the kernel's first —: one definition, which over the
//! kernel's root alone is the kernel image's hash, unchanged. `verify --project` recomputes it
//! from both roots, so it proves the kernel's sources and the application's: an edit of either,
//! or another release's kernel, is a mismatch.

use std::path::{Path, PathBuf};

use mt_boot::{BootError, BootErrorKind, BootOptions, BootPlan, plan_roots};
use mt_syntax::tonel::{Project, package_names, read_project};

use crate::session::{
    CorpusFound, DEFAULT_CORPUS, check_kernel_layout, find_corpus, own_corpus, primitive_effects,
};

/// `--project <dir>` and `--kernel <dir>` as a command parsed them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectArgs {
    /// `--project <dir>`: the application project's directory.
    pub project: Option<PathBuf>,
    /// `--kernel <dir>`: the kernel's corpus, instead of the one the binary finds.
    pub kernel: Option<PathBuf>,
}

impl ProjectArgs {
    /// Takes `--project <dir>` or `--kernel <dir>` at `args[*i]`, its value after it; answers
    /// whether it took one (`*i` then on the value).
    pub fn parse_flag(&mut self, args: &[&String], i: &mut usize) -> Result<bool, String> {
        let flag = args[*i].as_str();
        let slot = match flag {
            "--project" => &mut self.project,
            "--kernel" => &mut self.kernel,
            _ => return Ok(false),
        };
        *i += 1;
        let value = args
            .get(*i)
            .ok_or_else(|| format!("{flag} needs a directory"))?;
        if slot.is_some() {
            return Err(format!("{flag} is given twice"));
        }
        *slot = Some(PathBuf::from(value.as_str()));
        Ok(true)
    }

    /// The usage rules every command shares: `--kernel` belongs to a project.
    pub fn check(&self) -> Result<(), String> {
        if self.kernel.is_some() && self.project.is_none() {
            return Err(
                "`--kernel` needs `--project`: it names the kernel's corpus an application project is built over (ADR-035 B.2)"
                    .to_string(),
            );
        }
        Ok(())
    }

    /// Whether `--project` was given.
    pub fn is_project(&self) -> bool {
        self.project.is_some()
    }
}

/// A project resolved for a command: its `project.st`, the kernel's root and the application's
/// package names (B.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedProject {
    /// The project.
    pub project: Project,
    /// The kernel's corpus root.
    pub kernel: PathBuf,
    /// Where the binary found the kernel's corpus, `None` when `--kernel` named it.
    pub kernel_found: Option<CorpusFound>,
    /// The names of the packages under the project's sources root, in directory order.
    pub application: Vec<String>,
}

impl ResolvedProject {
    /// The two roots the image is built from: the kernel's, then the project's sources root.
    pub fn roots(&self) -> [PathBuf; 2] {
        [self.kernel.clone(), self.project.sources_root()]
    }

    /// The project's image, `<dir>/build/<name>.mtimage`.
    pub fn image(&self) -> PathBuf {
        self.project.image_path()
    }

    /// The project's image in the build directory `dir` instead of `<project>/build/`:
    /// `<dir>/<name>.mtimage` (`manytalk run --project … --build-dir <dir>`, so that
    /// processes started together on one project each build and load an image of their own;
    /// ADR-T01 F row H12, TESSERA's decision T28).
    pub fn image_in(&self, dir: &Path) -> PathBuf {
        dir.join(format!("{}.mtimage", self.project.name()))
    }

    /// Refuses a kernel of another runtime layout ([`check_kernel_layout`]). Without `--kernel` the
    /// search goes on to the binary's own corpus when the working directory's is gone.
    pub fn check_kernel(&self) -> Result<(), String> {
        let next = self.kernel_found.and_then(|_| own_corpus());
        check_kernel_layout(&self.kernel, next, None)
    }

    /// Plans both roots as `build` plans them, with this binary's primitive table.
    pub fn plan(&self, options: &BootOptions) -> Result<BootPlan, String> {
        let [kernel, sources] = self.roots();
        plan_roots(&[&kernel, &sources], options).map_err(|e| e.to_string())
    }

    /// The roots as the build's messages name them — the startup's message under `mcp` and
    /// `serve` —, a checkout's corpus said to be one (slice WS-CC3).
    pub fn describe(&self) -> String {
        let [kernel, sources] = self.roots();
        format!(
            "the kernel's corpus {}{} and the project's sources {}",
            kernel.display(),
            if self.kernel_found == Some(CorpusFound::Checkout) {
                " (the cargo checkout's that built this binary)"
            } else {
                ""
            },
            sources.display()
        )
    }
}

/// The kernel's corpus as the binary finds it, and where (ADR-035 B.2, ADR-021 G.1's order):
/// `corpus/` in the working directory, else next to the executable, else — since slice WS-CC3 —
/// the corpus of the cargo checkout that built the executable, when it is
/// `<checkout>/target/<profile>/manytalk` beside the workspace's `Cargo.toml`
/// ([`crate::session::checkout_corpus`]).
pub fn default_kernel() -> Result<(PathBuf, CorpusFound), String> {
    find_corpus().ok_or_else(|| {
        format!(
            "no kernel corpus: no {DEFAULT_CORPUS}/ in the working directory, next to the executable or in the cargo checkout that built it (give --kernel <dir>)"
        )
    })
}

/// Whether `root` is a kernel's corpus: one of its packages defines the class `Object`, which every other
/// class comes from. The file of a class has its name (`mt_syntax::tonel::read_package`), so none is read.
fn is_kernel(root: &Path) -> bool {
    std::fs::read_dir(root).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let package = entry.path();
            package.join("package.st").is_file() && package.join("Object.class.st").is_file()
        })
    })
}

/// Puts the kernel's corpus first among the `roots` that a command was given, the others in their order:
/// the build, the application's packages and the corpus hash go by the first (ADR-035 B.3). Where no
/// root is a kernel's, or two are, reading them says what is wrong.
pub fn kernel_first(roots: &mut [PathBuf]) {
    if let Some(at) = roots.iter().position(|root| is_kernel(root)) {
        roots[..=at].rotate_right(1);
    }
}

/// Resolves `--project` and `--kernel`: `None` without a project; else the project read from its
/// `project.st`, the kernel's root (a directory whose packages are a kernel's) and the application's
/// package names.
pub fn resolve(args: &ProjectArgs) -> Result<Option<ResolvedProject>, String> {
    args.check()?;
    let Some(dir) = &args.project else {
        return Ok(None);
    };
    let project = read_project(dir).map_err(|e| e.to_string())?;
    let (kernel, kernel_found) = match &args.kernel {
        Some(kernel) if kernel.is_dir() => (kernel.clone(), None),
        Some(kernel) => {
            return Err(format!("--kernel {}: not a directory", kernel.display()));
        }
        None => {
            let (kernel, found) = default_kernel()?;
            (kernel, Some(found))
        }
    };
    if !is_kernel(&kernel) {
        return Err(format!(
            "{} is not the kernel's corpus: none of its packages defines the class Object (--kernel <dir> names it)",
            kernel.display()
        ));
    }
    let application = package_names(&project.sources_root()).map_err(|e| e.to_string())?;
    Ok(Some(ResolvedProject {
        project,
        kernel,
        kernel_found,
        application,
    }))
}

/// Builds the project's image afresh for `command` (`run`, `serve`, `test`): both roots planned,
/// the image built with the load step and written atomically to `<dir>/build/<name>.mtimage`,
/// every message on standard error. Answers the image's path.
pub fn build_for(resolved: &ResolvedProject, command: &str) -> Result<PathBuf, String> {
    build_for_at(resolved, command, &resolved.image())
}

/// The image a process that serves the project read-only builds and loads (ADR-035 K.7, K6 (b);
/// slice WS-MV5): `<dir>/build/<name>.readonly-<pid>.mtimage`, its own, so that it neither
/// replaces the writing process's `<dir>/build/<name>.mtimage` nor loads one another start
/// replaced; removed at its stop, and by a later start once its process is gone
/// ([`remove_gone_readonly_images`]).
pub fn readonly_image(resolved: &ResolvedProject) -> PathBuf {
    readonly_image_of(resolved, std::process::id())
}

/// The read-only image of the process `pid` ([`readonly_image`]): what a supervisor removes when
/// its read-only child died (WS-RJ2).
pub fn readonly_image_of(resolved: &ResolvedProject, pid: u32) -> PathBuf {
    let image = resolved.image();
    let stem = image
        .file_stem()
        .map_or_else(|| "image".to_string(), |s| s.to_string_lossy().into_owned());
    image.with_file_name(format!("{stem}.readonly-{pid}.mtimage"))
}

/// The pid a read-only process's image names, when `name` is one: `<name>.readonly-<pid>.mtimage`.
fn readonly_pid(name: &str) -> Option<u32> {
    let stem = name.strip_suffix(".mtimage")?;
    let (_, pid) = stem.rsplit_once(".readonly-")?;
    pid.parse().ok()
}

/// Removes the images of read-only processes that are gone from the build directory `build` (a
/// killed one leaves its own; slice WS-MV5), with `is_gone` telling a pid that is surely gone.
pub fn remove_gone_readonly_images(build: &Path, is_gone: impl Fn(u32) -> bool) -> Vec<PathBuf> {
    let mut removed = Vec::new();
    let Ok(entries) = std::fs::read_dir(build) else {
        return removed;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(pid) = readonly_pid(&name)
            && pid != std::process::id()
            && is_gone(pid)
            && std::fs::remove_file(entry.path()).is_ok()
        {
            removed.push(entry.path());
        }
    }
    removed
}

/// [`build_for`] into the image at `image` (a read-only process's own, [`readonly_image`]). A kernel
/// of another runtime layout is refused ([`ResolvedProject::check_kernel`]).
pub fn build_for_at(
    resolved: &ResolvedProject,
    command: &str,
    image: &Path,
) -> Result<PathBuf, String> {
    resolved.check_kernel()?;
    let options = BootOptions {
        primitive_effects: primitive_effects(),
        ..BootOptions::default()
    };
    let plan = resolved.plan(&options)?;
    print_warnings(&plan.warnings);
    if !plan.is_ok() {
        for error in &plan.errors {
            errln!("{error}");
        }
        return Err(format!(
            "the project {} does not compile ({} error{}); no image built",
            resolved.project.name(),
            plan.errors.len(),
            if plan.errors.len() == 1 { "" } else { "s" }
        ));
    }
    let image = image.to_path_buf();
    if let Some(parent) = image.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let outcome =
        crate::build::build_application(&plan, &options, true, &resolved.application, &image)?;
    if !outcome.boot_transcript.is_empty() {
        errln!("boot transcript:\n{}", outcome.boot_transcript.trim_end());
    }
    if let Some(load) = outcome.load.as_ref().filter(|l| !l.transcript.is_empty()) {
        errln!("load transcript:\n{}", load.transcript.trim_end());
    }
    errln!(
        "manytalk {command}: built {} from {}",
        image.display(),
        resolved.describe()
    );
    Ok(image)
}

/// Whether the test named `Package.Class>>selector` belongs to one of `packages`.
pub fn is_test_of(name: &str, packages: &[String]) -> bool {
    packages.iter().any(|package| {
        name.strip_prefix(package.as_str())
            .is_some_and(|rest| rest.starts_with('.'))
    })
}

/// How many warnings of a kind a build prints.
const WARNINGS_OF_A_KIND: usize = 10;

/// Prints a plan's warnings on standard error: of each kind the first few, and how many more there are. `lint`
/// has them all.
pub fn print_warnings(warnings: &[BootError]) {
    for line in warning_lines(warnings) {
        errln!("warning: {line}");
    }
}

fn warning_lines(warnings: &[BootError]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut counts: Vec<(&BootErrorKind, usize)> = Vec::new();
    for warning in warnings {
        let at =
            (counts.iter().position(|(kind, _)| **kind == warning.kind)).unwrap_or_else(|| {
                counts.push((&warning.kind, 0));
                counts.len() - 1
            });
        counts[at].1 += 1;
        if counts[at].1 <= WARNINGS_OF_A_KIND {
            lines.push(warning.to_string());
        }
    }
    for (kind, count) in counts {
        if count > WARNINGS_OF_A_KIND {
            let of = match kind {
                BootErrorKind::BoundaryCapture => "what a block captures",
                BootErrorKind::Category => "the category of a method",
                _ => "the same",
            };
            lines.push(format!(
                "{} more about {of}: manytalk lint names all of them",
                count - WARNINGS_OF_A_KIND
            ));
        }
    }
    lines
}

/// Whether a method category is an extension category of one of `packages`
/// ([`mt_syntax::tonel::extension_package`]), so that an application's test added to a kernel test
/// class runs with the application's (the review's n5). `is_package` knows every package of the image:
/// where the kernel has Web-Tools, `*Web-Tools` is no category of an application's Web.
pub fn is_extension_of(
    category: Option<&str>,
    packages: &[String],
    is_package: impl Fn(&str) -> bool,
) -> bool {
    category
        .and_then(|category| mt_syntax::tonel::extension_package(category, is_package))
        .is_some_and(|named| packages.iter().any(|package| package == named))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// Three hundred wrong categories are no three hundred lines at every start.
    #[test]
    fn a_build_prints_a_few_warnings_of_each_kind_and_how_many_more_there_are() {
        let warning = |kind: BootErrorKind, line: usize| BootError {
            kind,
            path: "Shop/Object.extension.st".into(),
            line,
            column: 1,
            message: "wrong".to_string(),
        };
        let mut warnings: Vec<_> = (1..=12)
            .map(|line| warning(BootErrorKind::Category, line))
            .collect();
        assert_eq!(warning_lines(&warnings[..10]).len(), 10);
        warnings.insert(3, warning(BootErrorKind::BoundaryCapture, 99));
        let lines = warning_lines(&warnings);
        assert_eq!(lines.len(), 12);
        assert_eq!(lines[3], "Shop/Object.extension.st:99:1: wrong");
        assert_eq!(
            lines[11],
            "2 more about the category of a method: manytalk lint names all of them"
        );
    }

    #[test]
    fn the_flags_parse_once_each_and_the_kernel_needs_a_project() {
        let list = args(&["--project", "app", "--kernel", "k", "--project"]);
        let refs: Vec<&String> = list.iter().collect();
        let mut parsed = ProjectArgs::default();
        let mut i = 0;
        assert!(parsed.parse_flag(&refs, &mut i).unwrap());
        assert_eq!(i, 1);
        i += 1;
        assert!(parsed.parse_flag(&refs, &mut i).unwrap());
        i += 1;
        let error = parsed.parse_flag(&refs, &mut i).unwrap_err();
        assert!(error.contains("needs a directory"), "{error}");
        assert_eq!(parsed.project, Some(PathBuf::from("app")));
        assert_eq!(parsed.kernel, Some(PathBuf::from("k")));
        assert!(parsed.check().is_ok());
        let kernel_alone = ProjectArgs {
            project: None,
            kernel: Some(PathBuf::from("k")),
        };
        assert!(
            kernel_alone
                .check()
                .unwrap_err()
                .contains("needs `--project`")
        );
        let twice = args(&["--project", "a", "--project", "b"]);
        let refs: Vec<&String> = twice.iter().collect();
        let mut parsed = ProjectArgs::default();
        let mut i = 0;
        parsed.parse_flag(&refs, &mut i).unwrap();
        i += 1;
        assert!(
            parsed
                .parse_flag(&refs, &mut i)
                .unwrap_err()
                .contains("given twice")
        );
    }

    /// A fake checkout at `root` (slice WS-CC3): its `Cargo.toml` the workspace's or a package's,
    /// `crates/manytalk/` or not, `corpus/` or not, and three profiles' directories.
    fn checkout(root: &Path, workspace: bool, member: bool, corpus: bool) {
        std::fs::create_dir_all(root).unwrap();
        let manifest = if workspace {
            "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n"
        } else {
            "[package]\nname = \"other\"\n"
        };
        std::fs::write(root.join("Cargo.toml"), manifest).unwrap();
        if member {
            std::fs::create_dir_all(root.join("crates/manytalk")).unwrap();
            std::fs::write(root.join("crates/manytalk/Cargo.toml"), "[package]\n").unwrap();
        }
        if corpus {
            // What `is_kernel` asks for.
            let objects = root.join("corpus/Kernel-Objects");
            std::fs::create_dir_all(&objects).unwrap();
            for file in ["package.st", "Object.class.st"] {
                std::fs::write(objects.join(file), "").unwrap();
            }
        }
        for profile in ["target/release", "target/debug", "target/optimised"] {
            std::fs::create_dir_all(root.join(profile)).unwrap();
        }
    }

    /// Slice WS-CC3 (ADR-035 B.2's note): a checkout's binary, `<root>/target/<profile>/`, finds
    /// `<root>/corpus/` beside the workspace's `Cargo.toml` — and no other `corpus/`: a fake
    /// layout in a temporary directory, found and not found.
    #[test]
    fn a_checkouts_binary_finds_the_checkouts_corpus_and_no_other() {
        use crate::session::checkout_corpus;
        let base = std::env::temp_dir().join(format!("manytalk-checkout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // Found: every profile's directory of the checkout.
        let root = base.join("ManyTalk");
        checkout(&root, true, true, true);
        for profile in ["release", "debug", "optimised"] {
            assert_eq!(
                checkout_corpus(&root.join("target").join(profile)),
                Some(root.join("corpus")),
                "{profile}"
            );
        }
        // Not found: a directory not `target/<profile>/` — the root, `target/` itself, a cross
        // build's `target/<triple>/<profile>/`, a `bin/` beside the corpus.
        std::fs::create_dir_all(root.join("target/x86_64-pc-windows-msvc/release")).unwrap();
        std::fs::create_dir_all(root.join("bin")).unwrap();
        for dir in [
            root.clone(),
            root.join("target"),
            root.join("target/x86_64-pc-windows-msvc/release"),
            root.join("bin"),
        ] {
            assert_eq!(checkout_corpus(&dir), None, "{}", dir.display());
        }
        // Not found: no corpus, a corpus that is a file, a package's manifest instead of the
        // workspace's, another workspace (no crates/manytalk).
        for (name, workspace, member, corpus) in [
            ("no-corpus", true, true, false),
            ("package", false, true, true),
            ("other-workspace", true, false, true),
        ] {
            let other = base.join(name);
            checkout(&other, workspace, member, corpus);
            assert_eq!(
                checkout_corpus(&other.join("target/release")),
                None,
                "{name}"
            );
        }
        let file = base.join("corpus-file");
        checkout(&file, true, true, false);
        std::fs::write(file.join("corpus"), "not a directory").unwrap();
        assert_eq!(checkout_corpus(&file.join("target/release")), None);
        // Not found: a checkout's corpus further up the tree, under a project of its own that
        // cargo built into its own target/ (no Cargo.toml of the workspace's beside it).
        let nested = root.join("examples/app");
        std::fs::create_dir_all(nested.join("target/release")).unwrap();
        assert_eq!(checkout_corpus(&nested.join("target/release")), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Slice WS-CC3, its review's n4: G.1's order is kept — the working directory's `corpus/`,
    /// then the executable's, then the checkout's — and `--kernel` comes before all of them.
    #[test]
    fn the_working_directory_the_executable_and_kernel_come_before_the_checkout() {
        use crate::session::find_corpus_from;
        let base = std::env::temp_dir().join(format!("manytalk-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("ManyTalk");
        checkout(&root, true, true, true);
        let release = root.join("target/release");
        let here = base.join("work/corpus");
        // Nothing in the working directory or beside the executable: the checkout's.
        assert_eq!(
            find_corpus_from(&here, Some(&release)),
            Some((root.join("corpus"), CorpusFound::Checkout))
        );
        assert_eq!(find_corpus_from(&here, None), None);
        // A corpus/ beside the executable comes before the checkout's.
        std::fs::create_dir_all(release.join("corpus")).unwrap();
        assert_eq!(
            find_corpus_from(&here, Some(&release)),
            Some((release.join("corpus"), CorpusFound::Executable))
        );
        // The working directory's comes before both.
        std::fs::create_dir_all(&here).unwrap();
        assert_eq!(
            find_corpus_from(&here, Some(&release)),
            Some((here.clone(), CorpusFound::WorkingDirectory))
        );
        // `--kernel` names the kernel whatever the binary would find: no `kernel_found`, and the
        // roots' words say nothing of a checkout.
        let project = base.join("app");
        std::fs::create_dir_all(project.join("src")).unwrap();
        std::fs::write(
            project.join("project.st"),
            "\"An app.\"\nProject {\n\t#name : 'App',\n\t#sources : 'src'\n}\n",
        )
        .unwrap();
        let resolved = resolve(&ProjectArgs {
            project: Some(project.clone()),
            kernel: Some(root.join("corpus")),
        })
        .unwrap()
        .unwrap();
        assert_eq!(resolved.kernel, root.join("corpus"));
        assert_eq!(resolved.kernel_found, None);
        assert!(
            !resolved.describe().contains("checkout"),
            "{}",
            resolved.describe()
        );
        let found = ResolvedProject {
            kernel_found: Some(CorpusFound::Checkout),
            ..resolved
        };
        assert!(
            found
                .describe()
                .contains("(the cargo checkout's that built this binary) and"),
            "{}",
            found.describe()
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn tests_belong_to_their_package_by_its_whole_name() {
        let packages = vec!["Shapes".to_string(), "Shapes-Tests".to_string()];
        assert!(is_test_of("Shapes-Tests.ShapesTest>>testArea", &packages));
        assert!(is_test_of("Shapes.Probe>>testX", &packages));
        assert!(!is_test_of("ShapesExtra.ShapesTest>>testArea", &packages));
        assert!(!is_test_of("Kernel-Tests.IntegerTest>>testAdd", &packages));
        let known = |name: &str| ["Shapes", "Shapes-Tests", "Shapes-Extra"].contains(&name);
        let ours = |category| is_extension_of(category, &packages, known);
        assert!(ours(Some("*Shapes-Tests")));
        assert!(ours(Some("*Shapes-Tests-more")));
        assert!(ours(Some("*Shapes")));
        assert!(ours(Some("*Shapes-more")));
        // Another package's, whose name begins as one of ours does.
        assert!(!ours(Some("*Shapes-Extra")));
        assert!(!ours(Some("*Shapes-Extra-more")));
        assert!(!ours(Some("*ShapesExtra")));
        assert!(!ours(Some("*shapes")));
        assert!(!ours(Some("tests")));
        assert!(!ours(None));
    }

    #[test]
    fn a_read_only_process_s_image_names_its_pid_and_a_gone_one_s_is_removed() {
        assert_eq!(readonly_pid("Shapes.readonly-4242.mtimage"), Some(4242));
        assert_eq!(readonly_pid("Shapes.mtimage"), None);
        assert_eq!(readonly_pid("Shapes.readonly-x.mtimage"), None);
        let build = std::env::temp_dir().join(format!("manytalk-ro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&build);
        std::fs::create_dir_all(&build).unwrap();
        let gone = build.join("Shapes.readonly-7.mtimage");
        let live = build.join("Shapes.readonly-8.mtimage");
        let own = build.join(format!("Shapes.readonly-{}.mtimage", std::process::id()));
        let writer = build.join("Shapes.mtimage");
        for file in [&gone, &live, &own, &writer] {
            std::fs::write(file, b"x").unwrap();
        }
        assert_eq!(
            remove_gone_readonly_images(&build, |pid| pid == 7),
            vec![gone.clone()]
        );
        assert!(!gone.exists() && live.exists() && own.exists() && writer.exists());
        let _ = std::fs::remove_dir_all(&build);
    }
}
