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

use std::path::Path;
use std::time::{Duration, Instant};

use mt_boot::{
    BootOptions, BootPlan, BuildReport, HeapImageBuilder, ImageView, ValuesCompleter, image_flags,
    image_meta, known_classes, lower_plan, save_heap,
};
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
    /// The boot process's transcript output, if any.
    pub boot_transcript: String,
}

/// Lowers `plan`, runs the boot phase when `boot` is set, and writes the image to `path`.
pub fn build(
    plan: &BootPlan,
    options: &BootOptions,
    boot: bool,
    path: &Path,
) -> Result<BuildOutcome, String> {
    let started = Instant::now();
    let mut builder = HeapImageBuilder::new(
        Box::new(ValuesCompleter::new()),
        options.hash_salt,
        options.id_key,
    );
    let stats = lower_plan(plan, options, &mut builder).map_err(|e| e.to_string())?;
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
    if boot {
        session.boot()?;
        session.drain()?;
    }
    let boot_elapsed = boot_started.elapsed();
    // ADR-019 J.8 (§4.14.5; open question 12): an image keeps region 0 as its only shared region
    // until a boot-time use of §4.9.2's class-side shared allocation needs it to record more. A
    // shared region of ordinary objects the boot phase created refuses the save — its record
    // lives as long as the session, whether or not one of its objects survives.
    if session.interp.authority.has_shared_regions() {
        return Err(
            "cannot save the image: a shared region is live (an image keeps region 0 as its only shared region; ADR-019 J.8)"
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
    let boot_transcript = String::from_utf8_lossy(&reports.transcript.borrow()).into_owned();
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
    std::fs::write(path, &bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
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
        boot_transcript,
    })
}
