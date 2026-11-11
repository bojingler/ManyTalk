//! The **tag census** of a full collection and the hooks through which the runtime takes part in
//! one (ADR-022 J row 5, slice WS-A12.3; ADR-018 G.3 and its open question 6; ADR-001's amendment
//! "the tag space"; §2.1, §29, §29.1).
//!
//! A subdivision's tag is the 32-bit ownership tag of H1 (ADR-001). The authority tables retire a
//! tag when nobody can ever hold authority over its subdivision again (ADR-018 G.3), but an object
//! carrying it may still be reachable — through a retained alias, which must keep failing — so a
//! retired tag may be issued again only once no live object carries it. The collector visits every
//! live object, so it is where that is proved: while the copy moves an object it sets the bit of
//! the object's tag in a [`TagCensus`], a bitmap over the issued range, and after the copy, the
//! world still stopped, the runtime's [`CollectionHooks`] read which retired tags no bit names.
//! Reissuing a tag before such a proof would let a retained alias gain its new owner's authority.
//!
//! **What a census covers.** The tags from [`FIRST_CENSUSED_TAG`] below the limit the hooks ask
//! for — the tables' high-water mark: tags 0 (runtime-protected storage) and 1 (immutable
//! contents, completed values) are no subdivision's, and tag 2 is region 0's, which never retires
//! (ADR-001, `mt_core::layout::IMAGE_SHARED_TAG`), so the census never notes them. Objects in a
//! discarded attempt's chunks are not copied, so they carry nothing; every other survivor — of a
//! live attempt's chunks too — does.
//!
//! **Its cost** (§29.1: a pause grows with the live heap and the roots, not with the tag range).
//! Per copied object one subtraction and one comparison, and, for a tag inside the range that is
//! not the previous object's, one bit set — the first bit of a word recorded among the words
//! touched. The bitmap is kept from one collection to the next and only its touched words are
//! cleared after a census, so a census costs nothing per tag of the range: its words are allocated
//! zeroed and committed by the system as they are first written, and grow only with the
//! high-water mark, which the tables keep low by reissuing. A collection the hooks ask no census
//! of (nothing awaits a proof) pays the comparison alone.

use mt_core::layout::FIRST_DYNAMIC_TAG;

use crate::weak::{AttemptOwner, DefaultWeakPolicy, WeakPolicy};

/// The first tag a census covers: the first tag of a region created at run time
/// ([`mt_core::layout::FIRST_DYNAMIC_TAG`]). Below it lie the runtime tag 0, the immutable tag 1
/// and region 0's tag 2, which never retires (ADR-001).
pub const FIRST_CENSUSED_TAG: u32 = FIRST_DYNAMIC_TAG;

/// The tags the live objects of the last full collection carry, one bit per tag of the census's
/// range (see the module documentation). Owned by the shared heap and lent to the collection's
/// leader for the copy; [`CollectionHooks::census_taken`] reads it while the world is still
/// stopped.
#[derive(Debug, Default)]
pub struct TagCensus {
    /// One bit per tag below [`limit`](Self::limit): bit `t % 64` of word `t / 64` is set when a
    /// live object carries tag `t`. All zero outside a census.
    words: Vec<u64>,
    /// The words a bit was set in during the census, cleared when it ends.
    touched: Vec<u32>,
    /// One past the last tag covered; 0 outside a census.
    limit: u32,
    /// `limit - FIRST_CENSUSED_TAG` (saturating): a tag `t` is covered when `t -
    /// FIRST_CENSUSED_TAG`, wrapping, is below it — one comparison, which fails for every tag
    /// outside a census.
    span: u32,
    /// The tag noted last: an object's neighbours in the copy mostly share its subdivision.
    last: u32,
}

impl TagCensus {
    /// An empty census, covering nothing.
    pub fn new() -> TagCensus {
        TagCensus::default()
    }

    /// Opens a census of the tags below `limit` (the collection's leader, before the copy): the
    /// bitmap grows to cover them — a fresh zeroed vector, since outside a census every word is
    /// zero, so nothing is copied; doubling, but never beyond the 32-bit tag space's words.
    pub(crate) fn begin(&mut self, limit: u32) {
        const TAG_SPACE_WORDS: usize = 1 << (32 - 6);
        let need = (limit as usize).div_ceil(64);
        if self.words.len() < need {
            self.words = vec![0; need.max(self.words.len() * 2).min(TAG_SPACE_WORDS)];
        }
        debug_assert!(
            self.touched.is_empty(),
            "a census ends before the next one begins"
        );
        self.limit = limit;
        self.span = limit.saturating_sub(FIRST_CENSUSED_TAG);
        self.last = 0;
    }

    /// Notes that a live object carries `tag` (the copy, once per copied object; tag 0 is never
    /// covered, so the first object's comparison with `last` cannot hide a covered tag).
    #[inline]
    pub(crate) fn note(&mut self, tag: u32) {
        if tag.wrapping_sub(FIRST_CENSUSED_TAG) < self.span && tag != self.last {
            self.last = tag;
            let w = (tag / 64) as usize;
            let word = &mut self.words[w];
            if *word == 0 {
                self.touched.push(w as u32);
            }
            *word |= 1 << (tag % 64);
        }
    }

    /// Ends the census: the touched words are cleared, so the bitmap is all zero again.
    pub(crate) fn end(&mut self) {
        for &w in &self.touched {
            self.words[w as usize] = 0;
        }
        self.touched.clear();
        self.limit = 0;
        self.span = 0;
        self.last = 0;
    }

    /// `limit - FIRST_CENSUSED_TAG`, saturating: the range [`note`](Self::note) filters by, which
    /// the parallel copy's threads filter by before the leader notes their tags (ADR-032 A.5).
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    pub(crate) fn span(&self) -> u32 {
        self.span
    }

    /// One past the last tag the census covers (the limit its hooks asked for); 0 when no census
    /// was taken.
    pub fn limit(&self) -> u32 {
        self.limit
    }

    /// Whether a census was taken: it covers at least one tag.
    pub fn is_taken(&self) -> bool {
        self.span > 0
    }

    /// Whether the census proves that no live object carries `tag`: `tag` lies in the census's
    /// range and its bit is clear. `false` for every tag outside the range — region 0's, the
    /// reserved ones, the tags from the limit on —, about which a census proves nothing.
    pub fn proves_absent(&self, tag: u32) -> bool {
        tag.wrapping_sub(FIRST_CENSUSED_TAG) < self.span
            && (self.words[(tag / 64) as usize] >> (tag % 64)) & 1 == 0
    }

    /// The tags `64 * word ..= 64 * word + 63` the census proves absent, as a mask (bit `i` for tag
    /// `64 * word + i`): set for a tag inside the census's range whose bit is clear, clear for a
    /// tag a live object carries and for every tag outside the range. What the authority tables
    /// read 64 tags at a time.
    pub fn absent_mask(&self, word: u32) -> u64 {
        let first = u64::from(word) * 64;
        let (lo, hi) = (u64::from(FIRST_CENSUSED_TAG), u64::from(self.limit));
        if self.span == 0 || first + 64 <= lo || first >= hi {
            return 0;
        }
        let mut inside = u64::MAX;
        if first < lo {
            inside &= u64::MAX << (lo - first);
        }
        if hi < first + 64 {
            inside &= u64::MAX >> (first + 64 - hi);
        }
        let carried = self.words.get(word as usize).copied().unwrap_or(0);
        inside & !carried
    }

    /// How many distinct tags of the range live objects carry (diagnostics and tests; one pass
    /// over the touched words).
    pub fn tags_carried(&self) -> u64 {
        self.touched
            .iter()
            .map(|&w| u64::from(self.words[w as usize].count_ones()))
            .sum()
    }
}

/// The runtime's part in a full collection (ADR-022 J row 5): registered once per heap
/// ([`crate::SharedHeap::set_collection_hooks`]) and called by the collection's leader inside its
/// round, the world stopped both times — before the copy, which census to take, and after it,
/// what the census found. `mt_authority::TagReissue` implements it for the authority tables, which
/// reissue the retired tags a census proves absent.
///
/// Since slice WS-W2.1 (ADR-023 B.2, C) the hooks also answer each collection's **weak policy**
/// ([`weak_policy`](Self::weak_policy)), asked once per collection inside its round — after the
/// roots are traced, since a process traced inside a transaction attempt reports itself then
/// ([`crate::weak`]) — and carried by the copier (`gc::Copier`) beside its census, so that one
/// registration serves both; the default is [`DefaultWeakPolicy`], B.2's table without the tables.
pub trait CollectionHooks: Send + Sync {
    /// Before the copy, the world stopped: `Some(limit)` asks for a census of the tags below
    /// `limit` (the authority tables' high-water mark), `None` for none — nothing awaits a proof,
    /// so the copy notes nothing. It must not hold a lock the collection's roots take (the
    /// tables' trace takes their write lock).
    fn census_limit(&self) -> Option<u32>;

    /// After the copy and the weak pass, the world still stopped and nothing moved since: what the
    /// census found ([`TagCensus::proves_absent`], [`TagCensus::absent_mask`]). Called only when a
    /// census was taken, before the round releases the world.
    fn census_taken(&self, census: &TagCensus);

    /// The collection's weak policy (ADR-023 B.2, C.2, C.3; slice WS-W2.1), asked by the leader
    /// inside the round when the copy met a weak object, after every root set was traced and
    /// before the weak pass: `inside_attempts` are the owners the traced processes reported inside
    /// a transaction attempt ([`crate::weak::note_inside_attempt`]), whose regions hold their weak
    /// objects strongly for this collection. The policy may take the locks the roots' tracing took
    /// (they are released) and must not allocate in the heap; it is dropped before
    /// [`census_taken`](Self::census_taken). The default, for hooks that know no tables, is
    /// [`DefaultWeakPolicy`].
    fn weak_policy<'a>(&'a self, inside_attempts: &'a [AttemptOwner]) -> Box<dyn WeakPolicy + 'a> {
        let _ = inside_attempts;
        Box::new(DefaultWeakPolicy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_census_notes_the_covered_tags_and_proves_the_rest_absent() {
        // ADR-022 J row 5: the tags below the limit, from the first dynamic tag on; tags 0, 1 and
        // region 0's are never covered (ADR-001), nor is a tag from the limit on.
        let mut c = TagCensus::new();
        assert!(!c.is_taken() && !c.proves_absent(5), "no census, no proof");
        c.begin(200);
        assert!(c.is_taken() && c.limit() == 200);
        for tag in [0, 1, 2, 7, 7, 7, 64, 199, 200, 5_000] {
            c.note(tag);
        }
        assert_eq!(c.tags_carried(), 3, "7, 64 and 199");
        for tag in [7, 64, 199] {
            assert!(!c.proves_absent(tag), "{tag} is carried");
        }
        for tag in [3, 8, 63, 65, 198] {
            assert!(c.proves_absent(tag), "{tag} is absent");
        }
        for tag in [0, 1, 2, 200, 5_000, u32::MAX] {
            assert!(!c.proves_absent(tag), "{tag} lies outside the census");
        }
        // 64 tags at a time: word 0 holds tags 0..63, of which 3..63 are covered and 7 carried.
        assert_eq!(c.absent_mask(0), (u64::MAX << 3) & !(1 << 7));
        assert_eq!(c.absent_mask(1), !1, "64 is carried, 65 to 127 absent");
        // Word 3 holds tags 192..255: 192..199 covered, 199 carried.
        assert_eq!(c.absent_mask(3), 0b0111_1111);
        assert_eq!(c.absent_mask(4), 0, "beyond the limit");
        c.end();
        assert!(!c.is_taken() && c.tags_carried() == 0);
        assert!(
            c.words.iter().all(|&w| w == 0),
            "only the touched words were written"
        );
    }

    #[test]
    fn a_census_reuses_its_bitmap_and_grows_with_the_limit() {
        // The bitmap stays all zero between censuses, so a larger limit allocates a fresh zeroed
        // vector and a smaller one reuses it; a census only clears the words it touched.
        let mut c = TagCensus::new();
        c.begin(1_000);
        c.note(999);
        c.end();
        let words = c.words.len();
        c.begin(100);
        assert_eq!(c.words.len(), words, "reused");
        c.note(999);
        assert_eq!(c.tags_carried(), 0, "999 lies beyond this census's limit");
        assert!(c.proves_absent(99));
        c.end();
        c.begin(1_000_000);
        assert!(c.words.len() >= 1_000_000 / 64);
        c.note(999_999);
        assert!(!c.proves_absent(999_999) && c.proves_absent(999_998));
        c.end();
        assert!(c.words.iter().all(|&w| w == 0));
    }
}
