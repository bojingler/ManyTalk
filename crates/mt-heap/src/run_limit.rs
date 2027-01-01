//! The limit on what one run may allocate (ADR-019 B.12's amendment "a limit on what a run allocates"):
//! the heap's half of `Transaction allocationLimit:during:`.
//!
//! The worker counts the words of each allocation anyway ([`AllocStats`](crate::AllocStats)), so a limit adds no
//! count. Whoever runs a process under one sets it here for a stretch of steps ([`Heap::limit_allocation`]) and
//! takes away what was counted after it ([`Heap::end_allocation_limit`]). Between the two the heap compares where it
//! comes by rarely: where a chunk has no room left for a request, which is where every large object goes. An
//! allocation that finds room in its chunk asks nothing.
//!
//! So a request above what is left is refused before a chunk is taken or a collection led, with
//! [`AllocError::RunLimit`], unless the chunk in hand has room for it. That room is at most
//! [`CHUNK_WORDS`](crate::CHUNK_WORDS) words in each of the two chunks a run allocates from, its attempt's and the
//! committed one below it: [`OVERSHOOT_WORDS`] is how far a stretch can pass the limit.

use std::cell::Cell;

use mt_core::Format;

use crate::space::{CHUNK_WORDS, body_words, header_words};
use crate::{AllocError, Heap};

/// The most words that a run has allocated beyond its limit when it ends at it, if it is asked for its count after
/// each stretch of steps: what was left of the two chunks it allocates from.
pub const OVERSHOOT_WORDS: u64 = 2 * CHUNK_WORDS as u64;

/// A worker's limit. Its counts are those of the worker's `AllocStats`, all classes together.
pub(crate) struct RunLimit {
    /// The count at which no further chunk is opened. `u64::MAX` without a limit.
    ceiling: u64,
    /// The count from which on [`Heap::take_allocated`] has not answered yet.
    from: u64,
    /// Whether a request was refused since the limit was set.
    refused: Cell<bool>,
}

impl Default for RunLimit {
    fn default() -> RunLimit {
        RunLimit {
            ceiling: u64::MAX,
            from: 0,
            refused: Cell::new(false),
        }
    }
}

impl RunLimit {
    /// Whether there is a limit: the one comparison that a new chunk costs without one.
    #[inline]
    pub(crate) fn in_force(&self) -> bool {
        self.ceiling != u64::MAX
    }
}

impl Heap {
    /// From now on this worker allocates at most `words` further words, and up to [`OVERSHOOT_WORDS`] more that its
    /// chunks have room for. Until [`end_allocation_limit`](Self::end_allocation_limit).
    pub fn limit_allocation(&mut self, words: u64) {
        let now = self.words_allocated();
        self.run_limit = RunLimit {
            // One below the value that means no limit, which no count reaches.
            ceiling: now.saturating_add(words).min(u64::MAX - 1),
            from: now,
            refused: Cell::new(false),
        };
    }

    /// Whether there is a limit.
    pub fn allocation_is_limited(&self) -> bool {
        self.run_limit.in_force()
    }

    /// The words allocated under the limit since it was set, or since this was asked last. 0 without one.
    pub fn take_allocated(&mut self) -> u64 {
        if !self.run_limit.in_force() {
            return 0;
        }
        let now = self.words_allocated();
        now - std::mem::replace(&mut self.run_limit.from, now)
    }

    /// Takes the limit away. Answers what [`take_allocated`](Self::take_allocated) does, and whether the limit has
    /// refused a request.
    pub fn end_allocation_limit(&mut self) -> (u64, bool) {
        let words = self.take_allocated();
        let limit = std::mem::take(&mut self.run_limit);
        (words, limit.refused.get())
    }

    /// Runs `allocate` for the session in the middle of a limited run: what it allocates, a table that all processes
    /// share and that has to grow just now, neither counts nor is refused.
    pub fn outside_run_limit<T>(&mut self, allocate: impl FnOnce(&mut Heap) -> T) -> T {
        if !self.run_limit.in_force() {
            return allocate(self);
        }
        let limit = std::mem::take(&mut self.run_limit);
        let before = self.words_allocated();
        let answer = allocate(self);
        let more = self.words_allocated() - before;
        self.run_limit = RunLimit {
            ceiling: limit.ceiling.saturating_add(more).min(u64::MAX - 1),
            from: limit.from + more,
            ..limit
        };
        answer
    }

    /// Whether the limit has refused a request since it was set: for whoever makes an answer of its own of a refused
    /// allocation, and has to pass this one on.
    pub fn refused_by_run_limit(&self) -> bool {
        self.run_limit.refused.get()
    }

    /// Whether an object of `len` bytes could have room in this heap
    /// ([`SharedHeap::could_hold_bytes`](crate::SharedHeap::could_hold_bytes)) and under the limit of the run.
    pub fn could_hold_bytes(&self, len: usize) -> Result<(), AllocError> {
        let total = header_words(len).saturating_add(body_words(Format::Bytes, len));
        if self.past_run_limit(total) {
            return Err(self.refuse_by_run_limit());
        }
        self.shared.could_hold_bytes(len)
    }

    /// Every word that this worker has allocated, headers included.
    fn words_allocated(&self) -> u64 {
        self.alloc_stats.words.iter().sum()
    }

    /// Whether `total` words more would pass the limit.
    pub(crate) fn past_run_limit(&self, total: usize) -> bool {
        self.run_limit.in_force()
            && self.words_allocated().saturating_add(total as u64) > self.run_limit.ceiling
    }

    /// Notes that the limit has refused a request.
    #[cold]
    pub(crate) fn refuse_by_run_limit(&self) -> AllocError {
        self.run_limit.refused.set(true);
        AllocError::RunLimit
    }

    /// The refusal of an object of `len` elements, more than any may have. It is past every limit too.
    #[cold]
    pub(crate) fn too_long(&self, len: usize) -> AllocError {
        if self.run_limit.in_force() {
            self.refuse_by_run_limit()
        } else {
            AllocError::LengthTooLarge(len)
        }
    }
}

#[cfg(test)]
mod tests {
    use mt_core::{AttemptId, ClassIndex, WorkerId};

    use super::*;
    use crate::{AllocRequest, HeapConfig, RootSet};

    const W0: WorkerId = WorkerId(0);

    fn heap() -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 18,
            max_words: 1 << 24,
            ..HeapConfig::default()
        })
    }

    fn ask(heap: &mut Heap, len: usize) -> Result<(), AllocError> {
        let class = ClassIndex::new(2).unwrap();
        heap.alloc(W0, &mut RootSet::new(), AllocRequest::pointers(class, len))
            .map(|_| ())
    }

    #[test]
    fn a_large_request_past_the_limit_takes_no_chunk_and_leads_no_collection() {
        let mut heap = heap();
        heap.limit_allocation(200_000);
        let (chunks, collections) = (heap.chunks().len(), heap.collections());
        for len in [200_000, 1 << 30, 1 << 40, usize::MAX] {
            assert_eq!(ask(&mut heap, len), Err(AllocError::RunLimit), "{len}");
        }
        assert_eq!(heap.could_hold_bytes(1 << 50), Err(AllocError::RunLimit));
        assert_eq!(
            (heap.chunks().len(), heap.collections()),
            (chunks, collections)
        );
        // Exactly the limit: 199,998 elements and two words of header.
        assert_eq!(ask(&mut heap, 199_998), Ok(()));
        assert_eq!(heap.could_hold_bytes(1), Err(AllocError::RunLimit));
        assert_eq!(heap.end_allocation_limit(), (200_000, true));
        // Without the limit the same heap answers as before.
        assert_eq!(ask(&mut heap, 200_000), Ok(()));
        assert!(matches!(
            ask(&mut heap, usize::MAX),
            Err(AllocError::LengthTooLarge(_))
        ));
        assert_eq!(heap.end_allocation_limit(), (0, false));
    }

    #[test]
    fn what_a_stretch_allocates_past_its_limit_has_a_bound() {
        // Small objects, from a fresh chunk and from one in use, for the attempt and below it.
        for before in [0, 5, 20_000] {
            for limit in [0, 100, 70_000, 300_000] {
                let mut heap = heap();
                heap.begin_attempt(W0, AttemptId(7));
                for _ in 0..before {
                    ask(&mut heap, 3).unwrap();
                }
                heap.limit_allocation(limit);
                let mut turn = 0_u32;
                let refused = loop {
                    let class = ClassIndex::new(2).unwrap();
                    let request = AllocRequest::pointers(class, 3);
                    turn += 1;
                    let request = if turn.is_multiple_of(2) {
                        request.outside_attempt()
                    } else {
                        request
                    };
                    if let Err(error) = heap.alloc(W0, &mut RootSet::new(), request) {
                        break error;
                    }
                };
                assert_eq!(refused, AllocError::RunLimit);
                let (words, refused) = heap.end_allocation_limit();
                assert!(refused);
                // The five words that were refused would have passed it.
                assert!(words + 5 > limit, "{words} of {limit}");
                assert!(words <= limit + OVERSHOOT_WORDS, "{words} of {limit}");
            }
        }
    }

    #[test]
    fn what_the_session_allocates_meanwhile_does_not_count() {
        let mut heap = heap();
        heap.limit_allocation(300);
        ask(&mut heap, 98).unwrap();
        assert_eq!(heap.outside_run_limit(|heap| ask(heap, 300_000)), Ok(()));
        ask(&mut heap, 98).unwrap();
        assert_eq!(ask(&mut heap, 300_000), Err(AllocError::RunLimit));
        assert_eq!(heap.outside_run_limit(|heap| ask(heap, 300_000)), Ok(()));
        assert_eq!(heap.end_allocation_limit(), (200, true));
        assert_eq!(heap.outside_run_limit(|heap| ask(heap, 300_000)), Ok(()));
        assert_eq!(heap.end_allocation_limit(), (0, false));
    }

    #[test]
    fn under_stress_the_limit_is_exact() {
        // Every allocation collects first, and none finds a chunk in hand.
        let mut heap = heap();
        heap.set_gc_stress_every(1);
        heap.limit_allocation(52);
        for _ in 0..10 {
            ask(&mut heap, 3).unwrap();
        }
        assert_eq!(heap.take_allocated(), 50);
        assert_eq!(ask(&mut heap, 3), Err(AllocError::RunLimit));
        assert_eq!(ask(&mut heap, 0), Ok(()));
        assert_eq!(heap.end_allocation_limit(), (2, true));
    }
}
