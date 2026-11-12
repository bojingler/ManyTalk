//! The copy threads' placement (ADR-032 D.3; the owner's decision D94): copy thread *i* on the
//! *i*-th processor of the placement's order ([`Topology::order`]) — pinned with
//! `sched_setaffinity` on Linux and `SetThreadGroupAffinity` on Windows (either processor group) —
//! and on macOS, which gives a user process no affinity, at the QoS class
//! `QOS_CLASS_USER_INTERACTIVE`, which the system schedules on the performance cores first. Only
//! copy threads are placed, never the workers (D.3). Where a call fails the thread stays where the
//! system put it (D.8's fallback, placement `none`); [`ThreadPlacement`] counts both outcomes for
//! the diagnostics.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::topology::{Placement, Processor, Topology};

/// How the copy threads of a pool are placed: the placement, its processors in order, and the
/// threads placed and refused so far.
#[derive(Debug)]
pub struct ThreadPlacement {
    placement: Placement,
    order: Vec<Processor>,
    placed: AtomicUsize,
    refused: AtomicUsize,
}

impl ThreadPlacement {
    /// `placement` over `topology`: copy thread *i* on `topology.order(placement)[i]` where the
    /// processors are known (Linux, Windows), at the QoS class on macOS unless the placement is
    /// [`Placement::None`]; threads past the order stay unplaced.
    pub fn new(topology: &Topology, placement: Placement) -> ThreadPlacement {
        ThreadPlacement {
            placement,
            order: topology.order(placement),
            placed: AtomicUsize::new(0),
            refused: AtomicUsize::new(0),
        }
    }

    /// No placement: every thread where the system puts it.
    pub fn none() -> ThreadPlacement {
        ThreadPlacement {
            placement: Placement::None,
            order: Vec::new(),
            placed: AtomicUsize::new(0),
            refused: AtomicUsize::new(0),
        }
    }

    /// The placement asked for.
    pub fn placement(&self) -> Placement {
        self.placement
    }

    /// The processor copy thread `index` goes to, if any.
    pub fn processor(&self, index: usize) -> Option<Processor> {
        self.order.get(index).copied()
    }

    /// The threads placed so far, and those whose placement the system refused.
    pub fn outcomes(&self) -> (usize, usize) {
        (
            self.placed.load(Ordering::Relaxed),
            self.refused.load(Ordering::Relaxed),
        )
    }

    fn count(&self, took: bool) {
        let counter = if took { &self.placed } else { &self.refused };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    /// Places the calling thread, copy thread `index`, where the placement says, at the thread's
    /// start: the QoS class on macOS, the processor's affinity on Linux; nothing on Windows, whose
    /// threads [`on_spawn`](Self::on_spawn) places, and nothing for [`Placement::None`].
    pub fn on_thread(&self, index: usize) {
        if self.placement == Placement::None {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let _ = index;
            self.count(crate::macos::set_user_interactive());
        }
        #[cfg(target_os = "linux")]
        if let Some(processor) = self.processor(index) {
            self.count(crate::linux::pin_current_thread(processor.number));
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let _ = index;
    }

    /// Places copy thread `index` through its handle, just after its creation: Windows'
    /// `SetThreadGroupAffinity`, in the processor's group; nothing elsewhere, whose threads
    /// [`on_thread`](Self::on_thread) places. A thread placed this way may have begun its first
    /// wait already; a copy thread waits parked until a collection wakes it.
    pub fn on_spawn<T>(&self, index: usize, thread: &std::thread::JoinHandle<T>) {
        #[cfg(windows)]
        if self.placement != Placement::None
            && let Some(processor) = self.processor(index)
        {
            self.count(crate::windows::pin_thread(thread, processor));
        }
        #[cfg(not(windows))]
        let _ = (index, thread);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_of_threads_is_placed() {
        let topology = crate::topology::topology();
        let placement = std::sync::Arc::new(ThreadPlacement::new(&topology, Placement::Compact));
        let threads: Vec<_> = (0..4)
            .map(|index| {
                let own = std::sync::Arc::clone(&placement);
                let thread = std::thread::spawn(move || own.on_thread(index));
                placement.on_spawn(index, &thread);
                thread
            })
            .collect();
        threads.into_iter().for_each(|t| t.join().unwrap());
        let (placed, refused) = placement.outcomes();
        if cfg!(target_os = "macos") {
            assert_eq!((placed, refused), (4, 0), "the QoS class on every thread");
        }
        let none = ThreadPlacement::none();
        none.on_thread(0);
        assert_eq!(none.outcomes(), (0, 0));
        assert_eq!(none.processor(0), None);
    }
}
