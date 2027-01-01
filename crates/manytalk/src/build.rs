//! `manytalk build` = lower → boot → save (ADR-009).
//!
//! Lowering (`mt_boot::lower_plan`) produces the pre-boot heap. The boot phase starts the
//! interpreter on that heap, in this process, and runs `Smalltalk bootstrap` from a
//! shared-region process ([`crate::session::Session::boot`]), then runs every remaining process
//! to quiescence ([`crate::session::Session::drain`]: the init turns and messages of the actors
//! the boot spawned, ADR-017 H). A collection over the session's roots then reclaims the idle
//! actors nothing reaches (ADR-023 D.4, D.6; slice WS-W2.3). Every actor must then be idle: the
//! actor table and the authority marks become persisted roots 1 and 2
//! (`Interpreter::persist_actors`; a non-idle actor refuses the save, "actor 'X' is not idle").
//! The boot process and the interpreter are dropped afterwards, so the save's collection keeps
//! only what the boot made reachable from the image and the actor table. The image is then saved
//! with `mt_boot::save_heap`, its flags carrying `image_flags::IMAGE_FLAG_BOOTED`. The boot is
//! deterministic, so two builds stay byte-identical. `--no-boot` skips the phase and produces a
//! pre-boot image.
//!
//! # An application's build (ADR-035 B.3, B.7; slice WS-AP1)
//!
//! [`build_application`] builds an image from the kernel's corpus and an application's sources
//! root, planned as one corpus (`mt_boot::plan_roots`). The kernel's build is unchanged:
//! [`build`] is [`build_application`] with no application package, the same steps over the same
//! plan, so the same corpus gives the same bytes. With application packages the steps are:
//!
//! 1. **Lower** the plan without the application's methods: its classes exist in the pre-boot
//!    heap with empty method dictionaries, and no extension method of its stands on a kernel
//!    class, so that nothing of the application can run while the boot runs.
//! 2. **Boot** the kernel alone: `Smalltalk bootstrapExcept:` in the privileged boot process
//!    ([`Session::boot_except`]) initialises and seals the kernel's classes and seals the globals,
//!    and sends no message to an application class; then the work it left runs to quiescence.
//! 3. **The load step** (B.7 (a), the administrator's decision D119 question 5), in ordinary
//!    processes and from the host, never in the boot process: every method of the application's
//!    packages — its classes' and its extensions of kernel classes — is assembled from the plan's
//!    compiled method (`mt_boot::assemble_method_into_image`) and installed by an ordinary process
//!    through `Behavior >> privateAddSelector:withMethod:` (the code-modification primitive's
//!    method, as `PackageManager`'s class definitions install one, without the change record: the
//!    build announces nothing, since nothing subscribes before the image is saved, and the stream
//!    of ADR-035 K.3 starts with the image's first run; `primAddSelector:withMethod:` announces
//!    since slice WS-MV1); the facilities of the classes'
//!    `local`, `dynamic` and `once` bindings are built into region 0 as `classDefine` builds a
//!    run-time class's (`mt_boot::bind_facilities`, ADR-021 C.8 (a′)); every class whose class
//!    side defines `initialize` is sent it in an ordinary process of its own, in the packages'
//!    load order and each package's classes superclass first, under ADR-011 E.3 as a run-time
//!    class's `initialize` (a fresh identity object stored into a class-side binding fails the
//!    build with the violation's text); the work they left runs to quiescence; and the classes'
//!    class sides are sealed by the host (`Interpreter::seal_class_side_by_host`).
//! 4. **Save** as the kernel's build saves.
//!
//! The image is written atomically in both builds: to a temporary file beside its target,
//! `.<name>.writing-<pid>-<n>`, flushed to disk and renamed over the target, so that no reader
//! loads half an image and a failed write leaves the old image in place ([`write_atomically`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mt_boot::{
    BootOptions, BootPlan, BuildReport, HeapImageBuilder, ImageView, LiveWarning, PlannedClass,
    PlannedMethod, ValuesCompleter, assemble_method_into_image, bind_facilities, image_flags,
    image_meta, known_classes, lower_plan, save_heap,
};
use mt_core::Oop;
use mt_core::layout::special_objects;
use mt_heap::Roots;
use mt_values::{Values, ValuesState};

use crate::session::Session;

/// What a build produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildOutcome {
    /// The lowering report.
    pub report: BuildReport,
    /// Whether the boot phase ran.
    pub booted: bool,
    /// Wall-clock time of the boot phase.
    pub boot_elapsed: Duration,
    /// The steps the boot process's run took (`Session::boot_steps`), 0 without a boot: a count
    /// of the boot's work that a machine's speed does not move, which grows with an application's
    /// classes linearly (slice WS-K94, the size audit's F22).
    pub boot_steps: u64,
    /// The boot process's transcript output, if any.
    pub boot_transcript: String,
    /// The selector the boot process ran: `bootstrap`, or `bootstrapExcept:` in an application's
    /// build whose packages define classes; `None` without a boot.
    pub boot_selector: Option<&'static str>,
    /// The load step of an application's build (ADR-035 B.7), `None` in the kernel's.
    pub load: Option<LoadReport>,
    /// The compile warnings of the entry point, which `manytalk run --eval` gives for its expression.
    pub entry_warnings: Vec<LiveWarning>,
}

/// What the load step of an application's build did (ADR-035 B.7; slice WS-AP1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadReport {
    /// The application's methods installed: its classes' and its extensions of kernel classes.
    pub methods: usize,
    /// How many of them the step found absent from the image before it installed them, which is
    /// every one: none was installed while the boot ran (the review's m1).
    pub absent_before: usize,
    /// The facilities of `local`, `dynamic` and `once` bindings built (ADR-021 C.8 (a′)).
    pub facilities: usize,
    /// The classes whose class-side `initialize` ran, in that order.
    pub initialized: Vec<String>,
    /// The application's classes, whose class sides were sealed.
    pub classes: usize,
    /// Wall-clock time of the load step.
    pub elapsed: Duration,
    /// The transcript output of the load step's processes, if any.
    pub transcript: String,
}

/// Lowers `plan`, runs the boot phase when `boot` is set, and writes the image to `path`: the
/// kernel's build, [`build_application`] without an application package.
pub fn build(
    plan: &BootPlan,
    options: &BootOptions,
    boot: bool,
    path: &Path,
) -> Result<BuildOutcome, String> {
    build_application(plan, options, boot, &[], None, path)
}

/// The classes the packages `application` define, in the packages' load order (`plan.packages`)
/// and each package's classes in the plan's hierarchy order, superclass first.
///
/// The plan's classes are grouped by package in one pass (slice WS-K94, reading the boot's path
/// for the size audit's F22): a pass over every class for each package was O(P × C), quadratic
/// in an application that grows by packages.
fn application_classes<'p>(
    plan: &'p BootPlan,
    application: &BTreeSet<&str>,
) -> Vec<&'p PlannedClass> {
    let mut by_package: BTreeMap<&str, Vec<&'p PlannedClass>> = BTreeMap::new();
    for class in &plan.classes {
        if application.contains(class.package.as_str()) {
            by_package
                .entry(class.package.as_str())
                .or_default()
                .push(class);
        }
    }
    plan.packages
        .iter()
        .filter_map(|package| by_package.remove(package.as_str()))
        .flatten()
        .collect()
}

/// Lowers `plan`, runs the boot phase when `boot` is set, and writes the image to `path`, the
/// packages `application` names being an application's (ADR-035 B.3, B.7; the module
/// documentation): with none this is the kernel's build exactly; with some, their methods are
/// installed and their classes initialised in the load step after the boot, never in it. Without
/// `boot` the whole plan is lowered as it stands, a pre-boot image. `entry`, a project's `#run`, is
/// compiled as the image's entry point, which `manytalk run <image>` runs (the slot `ENTRY_POINT` of
/// the image's root, `nil` without one; the administrator's decision D273).
pub fn build_application(
    plan: &BootPlan,
    options: &BootOptions,
    boot: bool,
    application: &[String],
    entry: Option<&str>,
    path: &Path,
) -> Result<BuildOutcome, String> {
    let started = Instant::now();
    let application: BTreeSet<&str> = application.iter().map(String::as_str).collect();
    let deferred: Vec<&PlannedMethod> = if boot {
        plan.methods
            .iter()
            .filter(|m| application.contains(m.package.as_str()))
            .collect()
    } else {
        Vec::new()
    };
    let classes = if boot {
        application_classes(plan, &application)
    } else {
        Vec::new()
    };
    // The lowering's plan: the application's methods wait for the load step.
    let lowered: Cow<'_, BootPlan> = if deferred.is_empty() {
        Cow::Borrowed(plan)
    } else {
        Cow::Owned(BootPlan {
            methods: plan
                .methods
                .iter()
                .filter(|m| !application.contains(m.package.as_str()))
                .cloned()
                .collect(),
            ..plan.clone()
        })
    };
    let mut builder = HeapImageBuilder::new(
        Box::new(ValuesCompleter::new()),
        options.hash_salt,
        options.id_key,
    );
    let stats = lower_plan(&lowered, options, &mut builder).map_err(|e| e.to_string())?;
    drop(lowered);
    let heap_words = builder.heap().used_words();
    let objects_allocated = builder.heap().alloc_stats().count.iter().sum();
    let (heap, completer) = builder.into_parts();
    let state = ValuesState::from_bytes(&completer.state_bytes()).map_err(|e| e.to_string())?;
    let known = {
        let view = ImageView::new(&heap).map_err(|e| e.to_string())?;
        known_classes(&view).map_err(|e| e.to_string())?
    };
    let values = Values::restore(&heap, known, state).map_err(|e| e.to_string())?;
    let mut session = Session::over(heap, values, false, false);
    let boot_started = Instant::now();
    let mut load = None;
    let mut boot_selector = None;
    if boot {
        if classes.is_empty() {
            session.boot()?;
            boot_selector = Some("bootstrap");
        } else {
            let names: Vec<String> = classes.iter().map(|c| c.name.clone()).collect();
            session.boot_except(&names)?;
            boot_selector = Some("bootstrapExcept:");
        }
        session.drain()?;
    }
    let boot_elapsed = boot_started.elapsed();
    let boot_steps = session.boot_steps;
    let boot_output = session.reports.transcript.borrow().len();
    if !deferred.is_empty() || !classes.is_empty() {
        // ADR-035 K.2 (slice WS-MV1, the review's M1): the load step is the one extent in which
        // the private code-modification methods install for the host's own sends.
        session.interp.set_load_step(true);
        let loaded = load_application(&mut session, &deferred, &classes, options.include_sources);
        session.interp.set_load_step(false);
        let mut report = loaded?;
        report.transcript = String::from_utf8_lossy(
            session
                .reports
                .transcript
                .borrow()
                .get(boot_output..)
                .unwrap_or_default(),
        )
        .into_owned();
        load = Some(report);
    }
    let mut entry_warnings = Vec::new();
    if let Some(source) = entry {
        entry_warnings = session.doit_warnings(source);
        let method = session
            .compile_entry(source, options.include_sources)
            .map_err(|e| format!("#run of the project: {e}"))?;
        // Read after the compilation, which allocates.
        let root = session.heap.image_root();
        (session.heap).set_slot(root, special_objects::ENTRY_POINT, method);
    }
    // ADR-019 J.8 (§4.14.5; open question 12): an image keeps region 0 as its only shared region
    // until a boot-time use of §4.9.2's class-side shared allocation needs it to record more. A
    // shared region of ordinary objects the boot phase created refuses the save — its record
    // lives as long as the session, whether or not one of its objects survives.
    if session.interp.authority.has_shared_regions() {
        return Err(
            "cannot save the image: a shared region is live (an image keeps region 0 as its only shared region)"
                .to_owned(),
        );
    }
    // ADR-023 D.6 (slice WS-W2.3): a collection over the session's roots first — the save's own
    // collection keeps the persisted roots alone and never traces the ledger —, which reclaims the
    // idle actors nothing reaches (D.4), so that only the idle actors something reaches travel.
    {
        let mut roots: [&mut dyn Roots; 1] = [&mut session.interp];
        session.heap.collect(&mut roots);
    }
    let actors = session
        .interp
        .persist_actors(&mut session.heap)
        .map_err(|e| format!("cannot save the image: {e}"))?;
    let Session {
        mut heap,
        values,
        reports,
        ..
    } = session;
    let boot_transcript = String::from_utf8_lossy(
        reports
            .transcript
            .borrow()
            .get(..boot_output)
            .unwrap_or_default(),
    )
    .into_owned();
    let mut meta = image_meta(plan, options.include_sources);
    if boot {
        meta.flags |= image_flags::IMAGE_FLAG_BOOTED;
    }
    let state = values.state().to_bytes();
    let bytes = {
        save_heap(
            &mut heap,
            known.byte_array,
            &state,
            &mut |heap, oop| {
                values
                    .complete_bytes(heap, oop)
                    .map_err(mt_boot::CompleterError::Values)
            },
            &meta,
            actors.as_ref().map_or(&[], |roots| roots.as_slice()),
        )
        .map_err(|e| e.to_string())?
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    write_atomically(path, &bytes)?;
    Ok(BuildOutcome {
        report: BuildReport {
            stats,
            image_bytes: bytes.len(),
            heap_words,
            objects_allocated,
            elapsed: started.elapsed(),
        },
        booted: boot,
        boot_elapsed,
        boot_steps,
        boot_transcript,
        boot_selector,
        load,
        entry_warnings,
    })
}

/// The load step of an application's build (ADR-035 B.7 (a); the module documentation, step 3):
/// the application's `methods` installed, its `classes`' facilities built, their class-side
/// `initialize` sent in ordinary processes, the work they left drained and their class sides
/// sealed by the host. Every failure names the method or the class and fails the build.
fn load_application(
    session: &mut Session,
    methods: &[&PlannedMethod],
    classes: &[&PlannedClass],
    include_sources: bool,
) -> Result<LoadReport, String> {
    let started = Instant::now();
    // Every oop below is read again after an allocation, a GC point that may move it, Symbols
    // included (`Session::boot` reads its selector again for the same reason).
    const INSTALL: &str = "privateAddSelector:withMethod:";
    if session.symbol(INSTALL).is_none() {
        return Err(format!("the kernel defines no Behavior >> {INSTALL}"));
    }
    // ADR-035 B.7 and the slice's departure 1, pinned (the review's m1): no method of the
    // application is in the image before this step installs it — the lowering left them out, so
    // none could run while the boot ran.
    let mut absent_before = 0;
    for planned in methods {
        let owner = method_owner(session, &planned.class_name, planned.class_side);
        let view = ImageView::new(&session.heap).map_err(|e| e.to_string())?;
        if owner.is_some_and(|owner| view.method_at(owner, &planned.selector).is_some()) {
            return Err(format!(
                "the load step: {} >> {} is in the image before the load step installed it",
                planned.class_name, planned.selector
            ));
        }
        absent_before += 1;
    }
    for planned in methods {
        let side = if planned.class_side { " class" } else { "" };
        let what = format!(
            "installing {}{side} >> {} ({})",
            planned.class_name,
            planned.selector,
            planned.path.display()
        );
        let owner = method_owner(session, &planned.class_name, planned.class_side)
            .ok_or_else(|| format!("{what}: the image has no class {}", planned.class_name))?;
        let method = {
            let Session {
                heap,
                interp,
                values,
                ..
            } = &mut *session;
            assemble_method_into_image(
                heap,
                interp,
                values,
                &planned.method,
                owner,
                include_sources.then_some(planned.source.as_str()),
                planned.category.as_deref(),
                Default::default(),
            )
            .map_err(|e| format!("{what}: {e}"))?
        };
        // Read afresh: the assembly allocated (a GC point); nothing allocates between these
        // reads and the send, which roots its receiver and arguments before it allocates.
        let owner = method_owner(session, &planned.class_name, planned.class_side);
        let selector = session.symbol(&planned.selector);
        let install = session.symbol(INSTALL);
        let (Some(owner), Some(selector), Some(install)) = (owner, selector, install) else {
            return Err(format!("{what}: the class or a selector went missing"));
        };
        let pid = session
            .spawn_send(owner, install, &[selector, method])
            .map_err(|e| format!("{what}: {e}"))?;
        let outcome = session.run_bounded(pid);
        session.settled(&what, pid, outcome)?;
        session.forget(pid);
    }
    let mut facilities = 0;
    for class in classes {
        let oop = session
            .interp
            .global(&session.heap, &class.name)
            .ok_or_else(|| format!("the load step: the image has no class {}", class.name))?;
        let Session {
            heap,
            interp,
            values,
            ..
        } = &mut *session;
        facilities += bind_facilities(heap, interp, values, oop)
            .map_err(|e| format!("the load step: the facilities of {}: {e}", class.name))?;
    }
    let mut initialized = Vec::new();
    for class in classes {
        let defines = {
            let view = ImageView::new(&session.heap).map_err(|e| e.to_string())?;
            view.class_named(&class.name)
                .and_then(|oop| view.class_of(oop))
                .is_some_and(|metaclass| view.method_at(metaclass, "initialize").is_some())
        };
        if !defines {
            continue;
        }
        let what = format!("the load step's {} class >> initialize", class.name);
        let oop = session
            .interp
            .global(&session.heap, &class.name)
            .ok_or_else(|| format!("{what}: the image has no class {}", class.name))?;
        let initialize = session
            .symbol("initialize")
            .ok_or_else(|| format!("{what}: the image has no Symbol initialize"))?;
        let pid = session
            .spawn_send(oop, initialize, &[])
            .map_err(|e| format!("{what}: {e}"))?;
        let outcome = session.run_bounded(pid);
        session.settled(&what, pid, outcome)?;
        session.forget(pid);
        initialized.push(class.name.clone());
    }
    session.drain().map_err(|e| format!("the load step: {e}"))?;
    for class in classes {
        let oop = session
            .interp
            .global(&session.heap, &class.name)
            .ok_or_else(|| format!("the load step: the image has no class {}", class.name))?;
        let Session { heap, interp, .. } = &mut *session;
        interp
            .seal_class_side_by_host(heap, oop)
            .map_err(|e| format!("the load step: sealing {}: {e}", class.name))?;
    }
    Ok(LoadReport {
        methods: methods.len(),
        absent_before,
        facilities,
        initialized,
        classes: classes.len(),
        elapsed: started.elapsed(),
        transcript: String::new(),
    })
}

/// The class object bound to `class_name`, or its metaclass when `class_side`.
fn method_owner(session: &Session, class_name: &str, class_side: bool) -> Option<Oop> {
    let class = session.interp.global(&session.heap, class_name)?;
    if !class_side {
        return Some(class);
    }
    ImageView::new(&session.heap).ok()?.class_of(class)
}

/// How old a temporary file of an image's write must be before a later write takes it for a
/// leftover: a build writes and renames its temporary file within seconds, so one this old was
/// left by a write that was killed (the review's n3).
const LEFTOVER_AGE: Duration = Duration::from_secs(600);

/// Removes the temporary files beside `path` that earlier writes of it left (`.<name>.writing-*`,
/// [`temporary_beside`]) when they are older than [`LEFTOVER_AGE`]: a killed build's. A younger one
/// may be another build's write in progress, and stays. Failures are ignored: a leftover costs
/// disk only.
fn remove_leftovers(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let prefix = format!(".{}.writing-", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age >= LEFTOVER_AGE);
        if old && entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Flushes the directory entry of a rename to the disk where the platform allows it (the review's
/// n3): on POSIX the directory is opened and synced, so that a crash after the build cannot leave
/// the old name; Windows' `MoveFileExW` has no such step and needs none here.
fn sync_directory(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        if let Ok(handle) = std::fs::File::open(dir) {
            let _ = handle.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Distinguishes the temporary files of the writes one process makes at once (the tests' builds).
static WRITES: AtomicUsize = AtomicUsize::new(0);

/// The temporary file a write of `path` goes through: `.<name>.writing-<pid>-<n>` beside it.
fn temporary_beside(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map_or_else(|| "image".into(), |n| n.to_string_lossy().into_owned());
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.writing-{}-{n}", std::process::id()))
}

/// Writes `bytes` to `path` atomically (ADR-035 B.3; slice WS-AP1): to a temporary file beside
/// it ([`temporary_beside`]), flushed to the disk, then renamed over `path` — a rename within one
/// directory replaces the target in one step on POSIX and on Windows (`MoveFileExW` with
/// `MOVEFILE_REPLACE_EXISTING`) —, so that a reader finds the old image or the new one, never
/// half of one, and a failed write leaves the old image and removes the temporary file.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    remove_leftovers(path);
    let temporary = temporary_beside(path);
    let written = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)?;
        sync_directory(path);
        Ok(())
    })();
    written.map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        format!("cannot write {}: {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh scratch directory for `name`.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "manytalk-build-{name}-{}-{}",
            std::process::id(),
            WRITES.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// ADR-035 B.3 (slice WS-AP1): the image is written to a temporary file beside its target and
    /// renamed over it — the target replaced whole, no temporary file left —, and a write that
    /// fails leaves the old image and no temporary file.
    #[test]
    fn the_image_is_written_atomically() {
        let dir = scratch("atomic");
        let image = dir.join("kernel.mtimage");
        write_atomically(&image, b"first").unwrap();
        assert_eq!(std::fs::read(&image).unwrap(), b"first");
        write_atomically(&image, b"second, longer").unwrap();
        assert_eq!(std::fs::read(&image).unwrap(), b"second, longer");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["kernel.mtimage"]);
        let temporary = temporary_beside(&image);
        let name = temporary
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(
            name.starts_with(".kernel.mtimage.writing-") && temporary.parent() == Some(&dir),
            "{name}"
        );
        // A target that is a directory cannot be replaced: the rename fails, the temporary file
        // goes, and the directory stays.
        let blocked = dir.join("blocked.mtimage");
        std::fs::create_dir_all(blocked.join("inside")).unwrap();
        let error = write_atomically(&blocked, b"image").unwrap_err();
        assert!(error.starts_with("cannot write "), "{error}");
        assert!(blocked.join("inside").is_dir());
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["blocked.mtimage", "kernel.mtimage"]);
        // A directory that does not exist: nothing is written.
        assert!(write_atomically(&dir.join("missing/x.mtimage"), b"image").is_err());
        // A killed write's temporary file goes at the next write once it is old; a young one, which
        // may be another write in progress, stays (the review's n3).
        let old = dir.join(".kernel.mtimage.writing-1-0");
        let young = dir.join(".kernel.mtimage.writing-2-0");
        std::fs::write(&old, b"half").unwrap();
        std::fs::write(&young, b"half").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - LEFTOVER_AGE * 2)
            .unwrap();
        write_atomically(&image, b"third").unwrap();
        assert!(!old.exists() && young.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
