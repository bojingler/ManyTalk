//! The semispaces' memory on macOS and Linux (the administrator's decision D130; ADR-032 D.8's
//! amendment of 2026-11-21; slice WS-K30): fresh anonymous mappings, returned to the system when a
//! heap is dropped, so that a heap made after another was dropped pays the first touch of what it
//! touches alone.
//!
//! Before the slice the semispaces were the allocator's zeroed allocations, and macOS's allocator,
//! once a page of a freed block was touched, handed the block to the next heap's semispace and
//! cleared it whole: a second default heap in one process made both its 2 GiB semispaces resident
//! at once (4.1 GiB, from 2 MiB for the first), and a dropped heap's touched pages stayed resident
//! in the allocator. Linux's glibc maps such blocks afresh and unmaps them when freed, which the
//! mappings do on both systems by one path.
//!
//! The readings are the resident set as `ps -o rss=` reports it (KiB), the reading the benches'
//! memory columns take (`gc_costs`' sampled rows). Each test runs its case in a fresh process of
//! its own, this binary started again for that test alone ([`in_own_process`]): no other test's
//! heap moves its readings, and no block an earlier case of the process freed is there to be
//! reused, which would hide the defect (a case run after another on main 88b20485 found the freed
//! blocks resident already, and read nothing more). Each case compares readings of its own, with
//! bounds far from both the defect and the noise. Windows' semispaces are reservations committed
//! ahead of use (ADR-024 B.6), unchanged and not read here: the tests run on macOS and Linux.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use mt_core::{Branch, ClassIndex, Format, Oop, WorkerId};
use mt_heap::{AllocRequest, CLASS_CAPACITY, ClassRecord, Heap, HeapConfig, RootSet};

/// The variable that names, in the process [`in_own_process`] starts, the case it runs.
const CASE: &str = "MT_FRESH_SEMISPACES_CASE";

/// Runs `case`, the test `name`'s body, in a fresh process: this binary started again with `name`
/// as its exact filter and [`CASE`] naming it, where the test runs `case` itself; elsewhere the
/// test waits for that process and fails with it, its output passed on.
fn in_own_process(name: &str, case: fn()) {
    if std::env::var_os(CASE).is_some_and(|c| c == name) {
        case();
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args([name, "--exact", "--nocapture", "--test-threads", "1"])
        .env(CASE, name)
        .output()
        .expect("the case's process starts");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.status.success() && text.contains("1 passed"),
        "{name} in its own process: {}\n{text}",
        out.status
    );
}

const MIB: u64 = 1 << 20;

/// The class table's block (`ClassTable::default`: [`CLASS_CAPACITY`] records of 40 bytes), which
/// stays the allocator's (D130 approved the mappings for the semispaces alone): on macOS a heap
/// made after another was dropped finds it cleared whole, 40 MiB, the one remainder of the effect
/// (ADR-032 D.8's amendment of 2026-11-21 names it a departure).
const CLASS_TABLE_BYTES: u64 = CLASS_CAPACITY as u64 * 40;

/// Room for everything else a heap makes and touches when it is made, and for the readings' own
/// noise: a sixty-fourth of the 2 GiB a default semispace reserves, so that one semispace cleared
/// whole fails the bounds by far.
const MARGIN: u64 = 32 * MIB;

/// The process's resident set in bytes (`ps -o rss=`, KiB).
fn resident() -> u64 {
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps runs");
    let kib: u64 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("ps answers the resident set in KiB");
    kib * 1024
}

fn mib(bytes: u64) -> f64 {
    bytes as f64 / MIB as f64
}

/// A word class in `heap`.
fn words_class(heap: &Heap) -> ClassIndex {
    heap.classes_mut()
        .define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Words,
            branch: Branch::Identity,
            instance_size: 0,
            superclass: None,
            descriptor: None,
        })
        .expect("a class")
}

/// Allocates `objects` word objects of 32 Ki words (256 KiB) each in `heap`, all kept: their
/// zeroing touches every page of them, and no collection runs below the heap's threshold.
fn fill(heap: &mut Heap, objects: usize) -> RootSet {
    let class = words_class(heap);
    let mut roots = RootSet::new();
    for _ in 0..objects {
        let o = heap
            .alloc(
                WorkerId(0),
                &mut roots,
                AllocRequest::words(class, 32 << 10),
            )
            .expect("the allocation");
        roots.push(o);
    }
    assert_eq!(
        heap.stats().collections,
        0,
        "nothing collected while filling"
    );
    roots
}

/// D130 (slice WS-K30): a default heap made after another was dropped — the first having touched
/// some of its semispace, as every heap does — is resident about as the first was, within the
/// class table's block and [`MARGIN`]: its semispaces are fresh mappings, backed as touched. On
/// main before the slice the second heap made its two semispaces resident whole on macOS, 4 GiB
/// more (the review of WS-R1P.4, 2026-11-13).
#[test]
fn a_second_default_heap_is_resident_as_the_first() {
    in_own_process(
        "a_second_default_heap_is_resident_as_the_first",
        second_default_heap,
    );
}

fn second_default_heap() {
    let before_first = resident();
    let mut first = Heap::new(HeapConfig::default());
    let roots = fill(&mut first, 16);
    let first_made = resident();
    drop(roots);
    drop(first);
    let before_second = resident();
    let second = Heap::new(HeapConfig::default());
    let second_made = resident();
    drop(second);
    let first_growth = first_made.saturating_sub(before_first);
    let second_growth = second_made.saturating_sub(before_second);
    assert!(
        second_growth <= CLASS_TABLE_BYTES + MARGIN,
        "the second default heap made {:.0} MiB resident (the first {:.0} MiB, 4 MiB of objects \
         in it): its semispaces were not fresh",
        mib(second_growth),
        mib(first_growth)
    );
}

/// D130 (slice WS-K30): a dropped heap returns its semispaces' pages to the system: 256 MiB of
/// objects touched in its semispace leave the resident set when it is dropped. On main before the
/// slice macOS's allocator kept the freed blocks, their touched pages resident, and the resident
/// set did not fall.
#[test]
fn a_dropped_heap_returns_its_semispaces() {
    in_own_process("a_dropped_heap_returns_its_semispaces", dropped_heap);
}

fn dropped_heap() {
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 26,
        ..HeapConfig::default()
    });
    let before = resident();
    let roots = fill(&mut heap, 1024);
    let filled = resident();
    let touched = filled.saturating_sub(before);
    assert!(
        touched >= 192 * MIB,
        "256 MiB of objects made {:.0} MiB resident",
        mib(touched)
    );
    drop(roots);
    drop(heap);
    let dropped = resident();
    let returned = filled.saturating_sub(dropped);
    assert!(
        returned + MARGIN >= touched,
        "the dropped heap returned {:.0} MiB of the {:.0} MiB its objects made resident",
        mib(returned),
        mib(touched)
    );
}

/// The departure D130 leaves (ADR-032 D.8's amendment of 2026-11-21; slice WS-K30): the class
/// table's block stays the allocator's — the decision approved the mappings for the semispaces
/// alone —, so on macOS every heap after the first finds the freed 40 MiB block and clears it
/// whole, as the count-up's scratch heap avoided with a small table of its own (ADR-032 D.4, the
/// integrator's ruling of 2026-11-13). The test holds the remainder to that block: three default
/// heaps made one after another, each dropped before the next, make no more resident than the
/// first did, the class table's block and [`MARGIN`]; on Linux the block is mapped afresh too.
#[test]
fn the_class_tables_block_is_the_one_remainder() {
    in_own_process(
        "the_class_tables_block_is_the_one_remainder",
        three_default_heaps,
    );
}

fn three_default_heaps() {
    let start = resident();
    let mut peak = start;
    for _ in 0..3 {
        let mut heap = Heap::new(HeapConfig::default());
        let roots = fill(&mut heap, 4);
        peak = peak.max(resident());
        drop(roots);
        drop(heap);
    }
    let growth = peak.saturating_sub(start);
    assert!(
        growth <= CLASS_TABLE_BYTES + MARGIN + 4 * 256 * 1024,
        "three default heaps in turn made {:.0} MiB resident: more than the class table's \
         {:.0} MiB block",
        mib(growth),
        mib(CLASS_TABLE_BYTES)
    );
}
