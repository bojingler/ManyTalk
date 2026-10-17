//! Semispaces, allocation chunks and the physical object layout.

use mt_core::{AttemptId, Format, Header0, Oop};

/// Words of the two header words.
pub const HEADER_WORDS: usize = 2;
/// Distance between the virtual bases of the two semispaces; a space never grows past it.
pub const SPACE_STRIDE: u64 = 1 << 36;
/// Words in an ordinary allocation chunk (TLAB) and in a copy chunk of the collector.
pub const CHUNK_WORDS: usize = 1 << 16;
/// Words in the first chunk opened for a transaction attempt; doubled on every refill up to
/// [`CHUNK_WORDS`], so a short attempt wastes little space.
pub const ATTEMPT_CHUNK_WORDS: usize = 1 << 10;

/// One contiguous allocation chunk of the active space (ADR-006 hook 11).
///
/// Every object lies in exactly one chunk; the chunk's `attempt` is the attempt that was current
/// when it was opened (`None` for committed state). The chunk table is sorted by `start`
/// because chunks are carved from a space by a monotone bump pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// First word index of the chunk.
    pub start: usize,
    /// One past the last word the chunk may use.
    pub end: usize,
    /// One past the last word in use; `start..top` holds objects back to back.
    pub top: usize,
    /// The attempt the chunk belongs to; `None` for committed storage.
    pub attempt: Option<AttemptId>,
    /// Set by [`crate::Heap::discard_attempt`]: the next collection drops every object inside.
    pub discarded: bool,
}

impl Chunk {
    pub(crate) fn contains(&self, index: usize) -> bool {
        index >= self.start && index < self.top
    }
}

/// Mutator chunk size for a space of `capacity` words under a `max_words` bound: a sixteenth of
/// the space and a sixty-fourth of the bound, within `[64, CHUNK_WORDS]`, so that small heaps
/// still hold several chunks and chunk tails stay small against the bound.
pub(crate) fn chunk_words_for(capacity: usize, max_words: usize) -> usize {
    (max_words / 64).min(capacity / 16).clamp(64, CHUNK_WORDS)
}

/// Copy chunk size of the collector: depends on the bound only, never on the current capacity,
/// so that a heap and its restored image lay their objects out identically.
pub(crate) fn copy_chunk_words_for(max_words: usize) -> usize {
    (max_words / 64).clamp(64, CHUNK_WORDS)
}

/// Finds the chunk holding word `index` in a table sorted by `start`.
pub(crate) fn chunk_of(chunks: &[Chunk], index: usize) -> Option<usize> {
    let i = chunks.partition_point(|c| c.start <= index);
    (i > 0 && chunks[i - 1].contains(index)).then(|| i - 1)
}

/// One semispace: a vector of words with a virtual base address. A reference is
/// `base + 8 * word_index`; the vector may be reallocated at any time because no reference ever
/// denotes a machine address.
pub(crate) struct Space {
    pub(crate) words: Vec<u64>,
    pub(crate) base: u64,
    /// Bump pointer for chunk acquisition; everything above it is free.
    pub(crate) top: usize,
}

impl Space {
    pub(crate) fn new(base: u64, capacity: usize) -> Space {
        assert!(
            base != 0 && base & 7 == 0,
            "a space base is a non-zero multiple of 8"
        );
        Space {
            words: vec![0; capacity],
            base,
            top: 0,
        }
    }

    pub(crate) fn capacity(&self) -> usize {
        self.words.len()
    }

    /// Word index of a reference into this space.
    #[inline]
    pub(crate) fn index(&self, oop: Oop) -> usize {
        let addr = oop.raw();
        assert!(
            oop.is_reference() && addr >= self.base,
            "{oop:?} is not a reference into the space at {:#x}",
            self.base
        );
        let i = ((addr - self.base) >> 3) as usize;
        assert!(
            i < self.top,
            "{oop:?} lies above the allocated part of the space"
        );
        i
    }

    #[inline]
    pub(crate) fn address(&self, index: usize) -> Oop {
        Oop::from_address(self.base + (index as u64) * 8)
    }

    /// Carves `words` fresh words off the top, growing the vector up to `max_words`.
    pub(crate) fn acquire(&mut self, words: usize, max_words: usize) -> Option<usize> {
        let start = self.top;
        let end = start.checked_add(words)?;
        if end > self.words.len() {
            if end > max_words {
                return None;
            }
            let target = end.max(self.words.len().saturating_mul(2)).min(max_words);
            self.words.resize(target, 0);
        }
        self.top = end;
        Some(start)
    }

    pub(crate) fn reset(&mut self) {
        self.top = 0;
    }
}

/// The physical shape of one object: `[H0][H1][LEN?][body…]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shape {
    pub(crate) header: Header0,
    pub(crate) format: Format,
    /// Words before the body: 2, or 3 with an overflow length word.
    pub(crate) body_offset: usize,
    /// Element count in the unit of the format.
    pub(crate) len: usize,
    /// Body words.
    pub(crate) body_words: usize,
}

impl Shape {
    /// Total words occupied by the object.
    pub(crate) fn total_words(&self) -> usize {
        self.body_offset.saturating_add(self.body_words)
    }
}

/// Body words needed for `len` elements of `format`.
pub(crate) fn body_words(format: Format, len: usize) -> usize {
    match format {
        Format::Bytes => len.div_ceil(8),
        _ => len,
    }
}

/// Header words needed for `len` elements: 3 when the count does not fit the SIZE field.
pub(crate) fn header_words(len: usize) -> usize {
    if len > Header0::MAX_SIZE as usize {
        HEADER_WORDS + 1
    } else {
        HEADER_WORDS
    }
}

/// Reads the shape of the object whose H0 is at `index`. Returns `None` on an unassigned format
/// value (only possible in a corrupt image, which the loader rejects before relocating).
pub(crate) fn shape_at(words: &[u64], index: usize) -> Option<Shape> {
    let header = Header0::from_raw(*words.get(index)?);
    let format = header.format()?;
    let (body_offset, len) = if header.overflow_length() {
        (
            HEADER_WORDS + 1,
            usize::try_from(*words.get(index + HEADER_WORDS)?).ok()?,
        )
    } else {
        (HEADER_WORDS, header.size() as usize)
    };
    Some(Shape {
        header,
        format,
        body_offset,
        len,
        body_words: body_words(format, len),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_lookup_is_by_binary_search() {
        let mk = |start, top| Chunk {
            start,
            end: top + 10,
            top,
            attempt: None,
            discarded: false,
        };
        let chunks = [mk(0, 10), mk(20, 25), mk(25, 30)];
        assert_eq!(chunk_of(&chunks, 0), Some(0));
        assert_eq!(chunk_of(&chunks, 9), Some(0));
        assert_eq!(chunk_of(&chunks, 10), None, "between top and end");
        assert_eq!(chunk_of(&chunks, 19), None);
        assert_eq!(chunk_of(&chunks, 24), Some(1));
        assert_eq!(chunk_of(&chunks, 25), Some(2));
        assert_eq!(chunk_of(&chunks, 30), None);
        assert_eq!(chunk_of(&[], 3), None);
    }

    #[test]
    fn shapes_cover_bytes_and_overflow_lengths() {
        assert_eq!(
            (
                body_words(Format::Bytes, 0),
                body_words(Format::Bytes, 1),
                body_words(Format::Bytes, 17)
            ),
            (0, 1, 3)
        );
        assert_eq!(body_words(Format::Pointers, 5), 5);
        assert_eq!(
            (
                header_words(Header0::MAX_SIZE as usize),
                header_words(Header0::MAX_SIZE as usize + 1)
            ),
            (2, 3)
        );
        let class = mt_core::ClassIndex::new(3).unwrap();
        let plain = Header0::new(class, Format::Bytes, mt_core::Branch::Identity, 9).raw();
        let s = shape_at(&[plain, 0, 0, 0], 0).unwrap();
        assert_eq!(
            (s.body_offset, s.len, s.body_words, s.total_words()),
            (2, 9, 2, 4)
        );
        let big = Header0::new(class, Format::Words, mt_core::Branch::Identity, 0)
            .with_overflow_length()
            .raw();
        let s = shape_at(&[big, 0, 1 << 30], 0).unwrap();
        assert_eq!((s.body_offset, s.len, s.body_words), (3, 1 << 30, 1 << 30));
        assert_eq!(shape_at(&[0x7F << 8, 0], 0), None, "unassigned format");
        assert_eq!(shape_at(&[big, 0], 0), None, "missing length word");
    }

    #[test]
    fn spaces_grow_up_to_the_limit() {
        let mut s = Space::new(0x1000, 4);
        assert_eq!(s.acquire(3, 16), Some(0));
        assert_eq!(s.acquire(3, 16), Some(3));
        assert_eq!(s.capacity(), 8);
        assert_eq!(s.acquire(20, 16), None);
        assert_eq!(s.acquire(10, 16), Some(6));
        assert_eq!(s.capacity(), 16);
        assert_eq!(s.index(s.address(5)), 5);
        s.reset();
        assert_eq!(s.top, 0);
    }
}
