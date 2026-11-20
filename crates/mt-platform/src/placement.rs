//! The copy threads' placement (ADR-032 D.3; the owner's decision D94): copy thread *i* on the
//! *i*-th processor of the placement's order around the processor of the thread that makes the
//! pool ([`Topology::order_around`], [`crate::current_processor`]: the session's start thread,
//! which leads the count-up's copies) — pinned with `sched_setaffinity` on Linux and
//! `SetThreadGroupAffinity` on Windows (either processor group) — and on macOS, which gives a user
//! process no affinity, at the QoS class `QOS_CLASS_USER_INTERACTIVE`, which the system schedules
//! on the performance cores first. Only copy threads are pinned (D.3); the workers, never pinned,
//! are given a whole processor group on Windows only by the measuring build `worker-groups`
//! ([`crate::WorkerPlacement`], slice WS-N5; the administrator's decision D123 leaves them to
//! Windows in every shipped build, D.3's amendment of 2026-11-20). Where a
//! call fails the thread stays where the system put it (D.8's fallback, placement `none`);
//! [`ThreadPlacement`] counts both outcomes for the diagnostics.
//!
//! **Why around the leader** (slice WS-R1P.4, 2026-11-13, read on the owner's Linux machine): a
//! copy thread pinned to the processor, or the SMT sibling, of the unpinned thread that leads
//! the copy shares one core with it, and Linux leaves the leader there — the copy thread is
//! parked between copies, so the leader's processor shows no imbalance, and a woken copy thread
//! does not preempt the running leader. The count-up's leader forced onto copy thread 0's
//! processor found no break-even in 30 starts of 30 (the knee 1 for the whole session), onto its
//! sibling in 20 of 30. The order is made once, when the pool is: the leader of a later collection
//! is whichever worker leads it, and may run on a copy thread's core (ADR-032's notes). On Windows
//! the same held (slice WS-R1P.2, the owner's Windows machine: a leader held on copy thread 0's
//! processor found no break-even in 28 starts of 30, on its sibling in 16), and since the owner's
//! decision D98 (2026-11-13: "Ok for GetCurrentProcessorNumberEx on Windows.") its order is made
//! around the leader's processor too, read with `GetCurrentProcessorNumberEx` (slice WS-R1P.6).
//! macOS names no processors.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::topology::{Placement, Processor, Topology};

/// How the copy threads of a pool are placed: the placement, its processors in order, and the
/// threads placed and refused so far.
#[derive(Debug)]
pub struct ThreadPlacement {
    placement: Placement,
    order: Vec<Processor>,
    leader: Option<Processor>,
    placed: AtomicUsize,
    refused: AtomicUsize,
}

impl ThreadPlacement {
    /// `placement` over `topology`: copy thread *i* on the *i*-th processor of
    /// `topology.order_around(placement, current_processor())` — the order around the calling
    /// thread's processor, which leads the count-up's copies — where the processors are known
    /// (Linux, Windows), at the QoS class on macOS unless the placement is [`Placement::None`];
    /// threads past the order stay unplaced.
    pub fn new(topology: &Topology, placement: Placement) -> ThreadPlacement {
        let leader = crate::topology::current_processor();
        ThreadPlacement {
            placement,
            order: topology.order_around(placement, leader),
            leader,
            placed: AtomicUsize::new(0),
            refused: AtomicUsize::new(0),
        }
    }

    /// No placement: every thread where the system puts it.
    pub fn none() -> ThreadPlacement {
        ThreadPlacement {
            placement: Placement::None,
            order: Vec::new(),
            leader: None,
            placed: AtomicUsize::new(0),
            refused: AtomicUsize::new(0),
        }
    }

    /// The placement asked for.
    pub fn placement(&self) -> Placement {
        self.placement
    }

    /// The processor the pool's maker ran on when the order was made, which the order leaves out
    /// with its core (`None` where none is known: macOS).
    pub fn leader(&self) -> Option<Processor> {
        self.leader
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
                let (go, wait) = std::sync::mpsc::channel::<()>();
                let thread = std::thread::spawn(move || {
                    own.on_thread(index);
                    wait.recv().ok();
                    // Windows places the thread through its handle after its start: a wait after
                    // that, so that the thread runs again where its affinity allows.
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    crate::topology::current_processor()
                });
                placement.on_spawn(index, &thread);
                go.send(()).unwrap();
                thread
            })
            .collect();
        let read: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        let (placed, refused) = placement.outcomes();
        if cfg!(target_os = "macos") {
            assert_eq!((placed, refused), (4, 0), "the QoS class on every thread");
        }
        // On Windows each placed thread reads its processor back (D98; slice WS-R1P.6), the
        // maker's processor is known, and the order holds the topology's processors but those of
        // the maker's core.
        #[cfg(windows)]
        {
            let leader = placement.leader().expect("the maker's processor");
            for (index, processor) in read.iter().enumerate() {
                if placement.processor(index).is_some() {
                    assert_eq!(
                        *processor,
                        placement.processor(index),
                        "copy thread {index}"
                    );
                }
            }
            let core = topology
                .slices
                .iter()
                .flat_map(|slice| &slice.cores)
                .find(|core| core.processors.contains(&leader))
                .expect("the maker's core");
            let order: Vec<_> = (0..).map_while(|i| placement.processor(i)).collect();
            assert_eq!((placed, refused), (order.len().min(4), 0));
            assert_eq!(order.len(), topology.processors() - core.processors.len());
            assert!(
                order.iter().all(|p| !core.processors.contains(p)),
                "{order:?}"
            );
        }
        #[cfg(not(windows))]
        let _ = read;
        // The order leaves the maker's core out: none of the first four is its processor.
        if let Some(leader) = placement.leader() {
            assert!((0..4).all(|i| placement.processor(i) != Some(leader)));
        }
        let none = ThreadPlacement::none();
        none.on_thread(0);
        assert_eq!(none.outcomes(), (0, 0));
        assert_eq!(none.processor(0), None);
    }
}
