//! The numeric object ID across a save and a restore of the image (ADR-021 D.3; ADR-001's lazy
//! side table; Foundation §2.1, §2.5; slice WS-A11.1): an ID observed in a built image — through
//! `Heap::object_id`, what the `objectId` primitive behind `IdentityObject >> objectId` calls —
//! is recorded in the `IdTable`, which the image's protected-metadata segment persists, so the
//! same object answers the same ID after the image is saved and loaded again, and an object
//! observed only afterwards gets a fresh one. The corpus side (`InspectorPrimitivesTest`) covers
//! laziness, stability across a collection and the refusal of a value.

mod common;

use std::path::PathBuf;

use mt_boot::{ImageView, open_image_bytes};
use mt_core::Oop;
use mt_heap::{HeapConfig, Roots, Visit};

/// Oops a test holds across allocations and the save.
struct Held(Vec<Oop>);

impl Roots for Held {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.iter_mut().for_each(visitor);
    }
}

/// Builds the kernel image from `corpus/` into a scratch directory, or `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir =
        std::env::temp_dir().join(format!("manytalk-object-id-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    if common::kernel_from_check(&image) {
        return Some(image);
    }
    let built = common::manytalk_command()
        .args([
            "build",
            corpus.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .env_remove("MANYTALK_GC_STRESS")
        .output()
        .expect("the manytalk binary runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    Some(image)
}

/// The class object named `name` in the heap.
fn class_named(heap: &mt_heap::Heap, name: &str) -> Oop {
    ImageView::new(heap)
        .unwrap()
        .class_named(name)
        .unwrap_or_else(|| panic!("the image has no class {name}"))
}

#[test]
fn object_ids_survive_a_save_and_a_restore_of_the_image() {
    let Some(image) = kernel("round-trip") else {
        return;
    };
    let bytes = std::fs::read(&image).unwrap();
    let opened = open_image_bytes(&bytes, HeapConfig::default().base).expect("the image opens");
    let mut heap = opened.heap;
    let worker = heap.worker();
    // The lazy ID (§2.5): observing reserves it, a second observation answers the same.
    let observed = class_named(&heap, "OrderedCollection");
    let first = heap
        .object_id(worker, observed)
        .expect("the identity domain has room");
    assert_eq!(
        heap.object_id(worker, observed).unwrap(),
        first,
        "a repeated observation answers the same ID"
    );
    let other = class_named(&heap, "Set");
    let second = heap.object_id(worker, other).unwrap();
    assert_ne!(first, second, "two objects never share an ID");
    // The save collects first (the objects move) and persists the IdTable with the image.
    let mut persisted = Held(opened.roots.clone());
    let saved = heap
        .save(&mut [&mut persisted], &opened.meta)
        .expect("the heap saves");
    let reopened =
        open_image_bytes(&saved, HeapConfig::default().base).expect("the saved image opens");
    let mut heap = reopened.heap;
    let worker = heap.worker();
    let observed = class_named(&heap, "OrderedCollection");
    let other = class_named(&heap, "Set");
    assert_eq!(
        heap.object_id(worker, observed).unwrap(),
        first,
        "the ID observed before the save is the ID after the restore"
    );
    assert_eq!(heap.object_id(worker, other).unwrap(), second);
    // An object observed only now gets a fresh ID, distinct from the restored ones.
    let fresh = class_named(&heap, "Dictionary");
    let third = heap.object_id(worker, fresh).unwrap();
    assert_ne!(third, first);
    assert_ne!(third, second);
    assert_eq!(heap.object_id(worker, fresh).unwrap(), third);
}
