//! **Whether a primitive has stored before it asks to be issued again** (builds with debug assertions; ADR-019's
//! amendment on waiting accesses). A primitive that parks is issued again from its start, with its receiver and
//! arguments. So it may not have changed anything that was there before: it would change it twice, and a
//! cancellation that arrives while it waits would find it changed (§4.14.2: the access is left unperformed).
//!
//! [`watch`] notes the first store of this thread into an object that the primitive hasn't made itself, and
//! [`Watched::stored`] answers it. The runtime's own objects are left out, where whoever waits is registered. After a
//! collection nobody knows any more which objects are new, and later stores are not noted.

use std::cell::RefCell;

use mt_core::{Oop, Tag};

use crate::SharedHeap;

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

#[derive(Debug)]
struct Watch {
    /// The collections there had been when it began.
    collections: u64,
    /// What has been allocated since.
    made: Vec<Oop>,
    /// The first object stored into that was there before.
    stored: Option<Oop>,
}

/// A watch that has begun. The one before it goes on when this one ends.
#[derive(Debug)]
pub struct Watched {
    outer: Option<Watch>,
}

/// Begins to note the stores of this thread.
pub fn watch(heap: &SharedHeap) -> Watched {
    let begun = Watch {
        collections: heap.collections(),
        made: Vec::new(),
        stored: None,
    };
    Watched {
        outer: WATCH.replace(Some(begun)),
    }
}

impl Watched {
    /// Ends the watch, and answers the first object stored into that was there before it.
    pub fn stored(mut self) -> Option<Oop> {
        WATCH.replace(self.outer.take())?.stored
    }
}

/// `object` has just been allocated by this thread.
pub(crate) fn made(object: Oop) {
    WATCH.with_borrow_mut(|watch| {
        match watch {
            // Nothing can be noted where nothing may be allocated, and a store into what isn't noted says nothing.
            Some(watch) if mt_core::no_alloc::is_active() => watch.collections = u64::MAX,
            Some(watch) => watch.made.push(object),
            None => {}
        }
    });
}

/// This thread stores into `object`.
pub(crate) fn stores(heap: &SharedHeap, object: Oop) {
    WATCH.with_borrow_mut(|watch| {
        let Some(watch) = watch.as_mut().filter(|watch| watch.stored.is_none()) else {
            return;
        };
        if heap.collections() == watch.collections
            && heap.tag(object) != Tag::RUNTIME
            && !watch.made.contains(&object)
        {
            watch.stored = Some(object);
        }
    });
}
