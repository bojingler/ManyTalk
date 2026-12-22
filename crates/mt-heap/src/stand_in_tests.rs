//! Stand-ins in the heap (ADR-T01 D.1, the decision T10; slice tessera-hood-standin on the branch
//! `TESSERA`): an identity byte object of the stand-in's 24 bytes — a `Bytes` body whatever its
//! class's format — sealed by [`crate::SharedHeap::seal_stand_in`] keeps H0's `REMOTE`, its
//! hash, its tag 1 and its body through a copying collection, a sliding compaction, the heap
//! verifier after each, and an image's save and load; the loader and the verifier refuse the
//! bit on any other shape.

use mt_core::layout::stand_in;
use mt_core::{Branch, ClassIndex, Format, Header0, Header1, Oop, Tag, WorkerId};

use crate::{AllocRequest, Compaction, Heap, HeapConfig, ImageError, ImageMeta, RootSet};

const W0: WorkerId = WorkerId(0);
const BASE: u64 = 0x0000_7F00_0000_0000;

fn heap(compaction: Compaction) -> Heap {
    Heap::new(HeapConfig {
        initial_words: 1 << 16,
        max_words: 1 << 22,
        compaction,
        ..HeapConfig::default()
    })
}

/// A class of pointers whose instances a stand-in claims to be: only the header's format and size
/// shape an object, never its class (ADR-T01 D.1).
fn pointer_class() -> ClassIndex {
    ClassIndex::new(9).unwrap()
}

/// The body of a stand-in of `serial`, timeline `timeline`.
fn body(serial: u8, timeline: u64) -> [u8; stand_in::SIZE] {
    let mut body = [0u8; stand_in::SIZE];
    for (k, b) in body[..stand_in::OID_SIZE].iter_mut().enumerate() {
        *b = serial.wrapping_add(k as u8);
    }
    body[stand_in::TIMELINE..].copy_from_slice(&timeline.to_be_bytes());
    body
}

/// A stand-in as `standInNew` makes it, rooted.
fn stand_in(heap: &mut Heap, roots: &mut RootSet, serial: u8, timeline: u64) -> Oop {
    let oop = heap
        .alloc(
            W0,
            roots,
            AllocRequest::bytes(pointer_class(), stand_in::SIZE)
                .in_branch(Branch::Identity)
                .with_tag(Tag(5)),
        )
        .unwrap();
    let body = body(serial, timeline);
    heap.set_bytes(oop, &body);
    let oid: [u8; stand_in::OID_SIZE] = body[..stand_in::OID_SIZE].try_into().unwrap();
    heap.seal_stand_in(oop, stand_in::oid_hash(&oid));
    roots.push(oop);
    oop
}

/// What a stand-in is: its two header words and its body.
fn shape(heap: &Heap, oop: Oop) -> (Header0, Header1, Vec<u8>) {
    (
        heap.header0(oop),
        heap.header1(oop),
        heap.bytes(oop).to_vec(),
    )
}

fn assert_stand_in(heap: &Heap, oop: Oop, serial: u8, timeline: u64) {
    let (h0, h1, bytes) = shape(heap, oop);
    assert!(h0.remote() && heap.is_remote(oop), "{h0:?}");
    assert_eq!(
        (h0.class_index(), h0.format(), h0.branch(), h0.completed()),
        (
            pointer_class(),
            Some(Format::Bytes),
            Branch::Identity,
            false
        )
    );
    assert_eq!(bytes, body(serial, timeline));
    let oid: [u8; stand_in::OID_SIZE] = bytes[..stand_in::OID_SIZE].try_into().unwrap();
    assert_eq!(h1, Header1::new(stand_in::oid_hash(&oid), Tag::VALUE));
}

#[test]
fn a_stand_in_keeps_its_bit_hash_tag_and_body_through_copies_compactions_and_images() {
    for compaction in [Compaction::Never, Compaction::Always] {
        let mut heap = heap(compaction);
        let mut roots = RootSet::new();
        let nil = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(pointer_class(), 0))
            .unwrap();
        roots.push(nil);
        heap.set_nil(nil);
        // Garbage between the survivors, so that a copy and a slide move them.
        let mut kept = Vec::new();
        for serial in 0..40u8 {
            let _ = heap
                .alloc(W0, &mut roots, AllocRequest::pointers(pointer_class(), 7))
                .unwrap();
            kept.push((serial, u64::from(serial) << 56));
            stand_in(&mut heap, &mut roots, serial, u64::from(serial) << 56);
        }
        // A pointer object holding a stand-in: the reference is traced and relocated as any.
        let holder = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(pointer_class(), 1))
            .unwrap();
        heap.set_slot(holder, 0, roots.oops[1]);
        roots.push(holder);
        for round in 0..2 {
            let before = heap.stats().compactions;
            heap.collect(&mut [&mut roots]);
            assert_eq!(
                heap.stats().compactions - before,
                u64::from(compaction == Compaction::Always),
                "{compaction:?} compacts or copies"
            );
            heap.shared()
                .verify_heap()
                .unwrap_or_else(|fault| panic!("{compaction:?}, round {round}: {fault}"));
            for (k, &(serial, timeline)) in kept.iter().enumerate() {
                assert_stand_in(&heap, roots.oops[1 + k], serial, timeline);
            }
            assert_eq!(heap.slot(*roots.oops.last().unwrap(), 0), roots.oops[1]);
        }
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_with(&image, BASE, 1 << 22).unwrap();
        for (k, &(serial, timeline)) in kept.iter().enumerate() {
            assert_stand_in(&loaded.heap, loaded.roots[1 + k], serial, timeline);
        }
        loaded.heap.shared().verify_heap().expect("the loaded heap");
        // REMOTE on an object of another shape is a corrupt image: a stand-in's H1 with another
        // tag, then the pointer holder's H0 with the bit.
        let refused = Some(ImageError::Corrupt(
            "REMOTE on an object that is not a stand-in",
        ));
        let first = header_of(&image, heap.header1(roots.oops[1]).raw());
        let mut forged = image.clone();
        forged[first + 8 + 4..first + 16].copy_from_slice(&5u32.to_le_bytes());
        assert_eq!(Heap::load_with(&forged, BASE, 1 << 22).err(), refused);
        let held = header_of(&image, heap.header1(*roots.oops.last().unwrap()).raw());
        let mut forged = image.clone();
        forged[held] |= Header0::REMOTE as u8;
        assert_eq!(Heap::load_with(&forged, BASE, 1 << 22).err(), refused);
        // A stand-in marked RESIZED too (D205; both bits since the merge of main's 0.9.0), its
        // last body byte a valid count of dropped bytes, so that the resized object's own rule
        // passes it: a stand-in's body is whole.
        let mut forged = image.clone();
        forged[first] |= Header0::RESIZED as u8;
        forged[first + 16 + stand_in::SIZE - 1] = 1;
        assert_eq!(Heap::load_with(&forged, BASE, 1 << 22).err(), refused);
    }
}

#[test]
fn the_verifier_refuses_remote_on_another_shape() {
    let mut heap = heap(Compaction::Never);
    let mut roots = RootSet::new();
    let pointers = heap
        .alloc(W0, &mut roots, AllocRequest::pointers(pointer_class(), 3))
        .unwrap();
    roots.push(pointers);
    heap.collect(&mut [&mut roots]);
    let shared = std::sync::Arc::clone(heap.shared());
    shared.verify_heap().expect("whole");
    let o = roots.oops[0];
    let i = shared.index(o);
    let h0 = shared.active_space().load(i);
    shared.active_space().store(i, h0 | Header0::REMOTE);
    let fault = shared.verify_heap().unwrap_err();
    assert!(
        fault
            .to_string()
            .contains("REMOTE on an object that is not a stand-in"),
        "{fault}"
    );
    shared.active_space().store(i, h0);
    shared.verify_heap().expect("whole again");
    // A stand-in carrying RESIZED (D205) is no stand-in either.
    let _ = stand_in(&mut heap, &mut roots, 1, 7);
    heap.collect(&mut [&mut roots]);
    shared.verify_heap().expect("whole with a stand-in");
    let i = shared.index(roots.oops[1]);
    let h0 = shared.active_space().load(i);
    shared.active_space().store(i, h0 | Header0::RESIZED);
    let fault = shared.verify_heap().unwrap_err();
    assert!(
        fault
            .to_string()
            .contains("REMOTE on an object that is not a stand-in"),
        "{fault}"
    );
    shared.active_space().store(i, h0);
}

/// The byte offset in `image` of the H0 word of the one object whose H1 is `h1` (the segments
/// are 8-byte aligned).
fn header_of(image: &[u8], h1: u64) -> usize {
    let h1 = h1.to_le_bytes();
    let found: Vec<usize> = (8..image.len() - 7)
        .step_by(8)
        .filter(|&k| image[k..k + 8] == h1)
        .collect();
    assert_eq!(found.len(), 1, "the H1 {h1:?} occurs once");
    found[0] - 8
}
