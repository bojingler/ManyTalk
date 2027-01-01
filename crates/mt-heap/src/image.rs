//! `.mtimage` save and restore (ADR-005): header, protected-metadata segment, heap segment,
//! symbol-table segment placeholder; little-endian, 8-byte aligned; restored by a copying
//! relocation pass into a fresh heap at the loader's base.
//!
//! Since M2 slice 2 a save is a round of the handshake (every other worker parked, their roots
//! lent): the heap is collected and serialised with the world stopped, as ADR-011 A.2 step 8
//! requires. The loader builds a shared heap with as many worker slots as the image saved hash
//! streams for and attaches worker 0, whose stream continues where the saved one stopped.

use std::sync::atomic::Ordering;

use mt_core::layout::{shared_storage_object, special_objects, well_known_classes};
use mt_core::{AttemptId, Branch, ClassIndex, Format, Header0, Header1, Oop, OopKind, WorkerId};

use crate::alloc::WorkerState;
use crate::classes::{ClassRecord, ClassTable, ImmediateClasses};
use crate::gc::{Cause, Visit};
use crate::handshake::RoundKind;
use crate::ids::{IdGenerator, IdTable};
use crate::space::{CHUNK_WORDS, Chunk, SPACE_STRIDE, Space, shape_at};
use crate::{Heap, HeapConfig, RootSet, Roots, SharedHeap, lock};

/// The first eight bytes of every image.
pub const MAGIC: [u8; 8] = *b"MTIMAGE\0";
/// The format version this crate writes, and the one it reads: until 1.0 no image of another
/// format is loaded (ADR-039 G; the administrator's decision D201 (1)), since an image is a build
/// artefact its sources rebuild (§33, decision D2). 2 since 0.9.0's first batch: the symbol table
/// hashed (ADR-038 B; slice WS-S1) and every method dictionary (ADR-039 B; slice WS-M1). 3 since
/// array literals are values (ADR-042 B; spec §1.11): the file's structure is format 2's, but the
/// literal frames of an image of format 2 hold read-only `Array`s, whose meaning has gone. 4 has
/// format 3's structure and two reasons. Since TESSERA was merged (runtime layout 15; ADR-005's note on
/// it) there is the header bit of a stand-in, which a binary that reads format 3 does not know: it would
/// take one for an ordinary object of its class. And the runtime fills the slots of a
/// `FootprintDescriptor` otherwise (runtime layout 16; ADR-005's note on it): the kernel in an image of
/// format 3 reads the object of a range from a slot that is `nil` now. 5 since most Floats are
/// immediates (runtime layout 17; ADR-001's amendment on SmallFloats): a Float has one form, and an
/// image of format 4 has objects of Floats that are immediates now.
pub const FORMAT_VERSION: u64 = 5;
const SEGMENT_METADATA: u64 = 1;
const SEGMENT_HEAP: u64 = 2;
const SEGMENT_SYMBOLS: u64 = 3;
const SEGMENTS: u64 = 3;
const NONE_WORD: u64 = u64::MAX;

/// Header fields owned by the image builder, stored verbatim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageMeta {
    /// Bytecode version (ADR-005); a placeholder until codegen fixes it.
    pub bytecode_version: u64,
    /// Content hash of the corpus the image was built from (`manytalk verify`); zero placeholder.
    pub corpus_content_hash: [u8; 32],
    /// Image flags; none defined yet.
    pub flags: u64,
}

/// Why an image could not be written or read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// The bytes end before the structure does.
    Truncated,
    /// Not an `.mtimage`.
    BadMagic,
    /// A format version this crate does not read.
    UnsupportedVersion(u64),
    /// Structurally invalid content; the text names the first check that failed.
    Corrupt(&'static str),
    /// Saving while an attempt is open or undecided (assumption A7: saves happen at quiescence).
    AttemptOpen(AttemptId),
    /// The ceiling or the fixed heap leaves the image no room (ADR-031 J.2, ADR-032 E.8): what
    /// the image needs in the option's unit — the heap's memory over both semispaces for a ceiling
    /// (`--heap-limit`), a semispace's words for a fixed heap (`--heap-fixed`) — once loaded (or,
    /// when it does not even fit the reservation, as saved).
    BelowHeapLimit {
        /// The ceiling or the fixed heap, in bytes.
        limit_bytes: u64,
        /// The bytes the image needs in the same unit.
        image_bytes: u64,
        /// Whether the bound was a fixed heap (`--heap-fixed`) rather than a ceiling.
        fixed: bool,
    },
    /// The system refused the heap's reservation (ADR-032 E.9, the review's minor finding 9):
    /// `manytalk` reports it as a usage error under `--heap-limit` and halves its default ceiling.
    ReservationRefused {
        /// The bytes both semispaces asked for.
        bytes: u64,
    },
    /// Saving a heap whose load formed the frozen code region (ADR-033 stage C, G.5, H.1; slice
    /// WS-FC1, where the prototype asserted): only `manytalk build` saves, from a heap no load
    /// gave a region; a running image's save would thaw the region first, copying its live
    /// objects back as the semispace's, which is M10's to build with that save (ADR-035 J1 (d)).
    FrozenRegion,
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageError::Truncated => f.write_str("truncated image"),
            ImageError::BadMagic => f.write_str("not a ManyTalk image"),
            ImageError::UnsupportedVersion(v) => write!(
                f,
                "unsupported image format version {v}: this ManyTalk reads format \
                 {FORMAT_VERSION}; rebuild it with `manytalk build` (or `build --project`)"
            ),
            ImageError::Corrupt(what) => write!(f, "corrupt image: {what}"),
            ImageError::AttemptOpen(a) => write!(f, "cannot save: attempt {} is open", a.0),
            ImageError::BelowHeapLimit {
                limit_bytes,
                image_bytes,
                fixed,
            } => write!(
                f,
                "the {} of {limit_bytes} bytes is below what the image needs: {image_bytes} bytes",
                if *fixed { "fixed heap" } else { "heap limit" }
            ),
            ImageError::ReservationRefused { bytes } => write!(
                f,
                "the system refused to reserve {bytes} bytes for the heap's two semispaces"
            ),
            ImageError::FrozenRegion => f.write_str(
                "cannot save: the heap holds a frozen code region, and a running image's save, \
                 which would thaw it first, is not built",
            ),
        }
    }
}

impl std::error::Error for ImageError {}

/// A restored image.
pub struct LoadedImage {
    /// The heap at the requested base: the handle of worker 0 over the shared heap.
    pub heap: Heap,
    /// The persisted roots, in the order the saver's `Roots` produced them, relocated.
    pub roots: Vec<Oop>,
    /// The builder's header fields.
    pub meta: ImageMeta,
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn oop(&mut self, o: Oop) {
        self.u64(o.raw());
    }

    fn option(&mut self, v: Option<u64>) {
        self.u64(v.unwrap_or(NONE_WORD));
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn u64(&mut self) -> Result<u64, ImageError> {
        let b = self
            .bytes
            .get(self.pos..self.pos + 8)
            .ok_or(ImageError::Truncated)?;
        self.pos += 8;
        Ok(u64::from_le_bytes(b.try_into().expect("eight bytes")))
    }

    fn oop(&mut self) -> Result<Oop, ImageError> {
        self.u64().map(Oop::from_raw)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ImageError> {
        let b = self
            .bytes
            .get(self.pos..self.pos.checked_add(n).ok_or(ImageError::Truncated)?)
            .ok_or(ImageError::Truncated)?;
        self.pos += n;
        Ok(b)
    }

    fn remaining_words(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos) / 8
    }

    /// A count of items of `words_each` words that must fit in the rest of the segment.
    fn count(&mut self, words_each: usize) -> Result<usize, ImageError> {
        let n = usize::try_from(self.u64()?).map_err(|_| ImageError::Corrupt("count"))?;
        if n.checked_mul(words_each)
            .is_none_or(|w| w > self.remaining_words())
        {
            return Err(ImageError::Truncated);
        }
        Ok(n)
    }

    fn option(&mut self) -> Result<Option<u64>, ImageError> {
        let v = self.u64()?;
        Ok((v != NONE_WORD).then_some(v))
    }

    fn class_index(&mut self) -> Result<Option<ClassIndex>, ImageError> {
        match self.option()? {
            None => Ok(None),
            Some(v) => u32::try_from(v)
                .ok()
                .and_then(ClassIndex::new)
                .map(Some)
                .ok_or(ImageError::Corrupt("class index")),
        }
    }

    fn done(&self) -> Result<(), ImageError> {
        if self.pos == self.bytes.len() {
            Ok(())
        } else {
            Err(ImageError::Corrupt("trailing segment bytes"))
        }
    }
}

impl Heap {
    /// Serialises the heap. Leads a round of the handshake (every other worker parked), collects
    /// first (so the image holds only live objects and no discarded chunk) and records the oops
    /// of `roots`, in trace order, as the persisted roots that [`Heap::load`] hands back. The
    /// collection copies at one thread, as the loader's relocation does, so that the saved heap and
    /// its restored image lay their objects out alike (ADR-032 A.2, C.4; `Cause::Save`).
    ///
    /// A heap whose load formed the frozen code region does not save:
    /// [`ImageError::FrozenRegion`] (ADR-033 G.5; slice WS-FC1), before anything is collected.
    pub fn save(
        &mut self,
        roots: &mut [&mut dyn Roots],
        meta: &ImageMeta,
    ) -> Result<Vec<u8>, ImageError> {
        if let Some(a) = self.open_attempt() {
            return Err(ImageError::AttemptOpen(a));
        }
        // ADR-033 stage C (G.5, H.1; slice WS-FC1): only the builder's heap saves, which no load
        // gave a region; a running image's save would thaw the region first (M10's, not built),
        // so a heap with one is refused here, where the prototype asserted.
        if self.shared.frozen_code().formed {
            return Err(ImageError::FrozenRegion);
        }
        let mut out = None;
        let mut target = Some(&mut out);
        while !self.lead(roots, RoundKind::Collect, Cause::Save, 0, |heap, roots| {
            if let Some(slot) = target.take() {
                *slot = Some(heap.write_image(roots, meta));
            }
        }) {}
        Ok(out.expect("the save ran inside the round it led"))
    }

    /// The bytes of the collected heap, with the world stopped.
    fn write_image(&self, roots: &mut [&mut dyn Roots], meta: &ImageMeta) -> Vec<u8> {
        let shared: &SharedHeap = &self.shared;
        let mut persisted = Vec::new();
        for r in roots.iter_mut() {
            r.trace(Visit::Read, &mut |o| persisted.push(*o));
        }
        let space = shared.active_space();

        let mut md = Writer::default();
        md.u64(space.base);
        md.oop(shared.nil());
        md.oop(shared.image_root());
        let idgen = shared.id_generator();
        md.u64(idgen.high_water_mark());
        md.u64(idgen.key());
        // The hash streams: this worker's current state first, then every other worker's state
        // as published at its last safepoint or detach (a slot never attached has none).
        let mut streams = vec![self.state.hash_state()];
        for slot in shared.slots() {
            if slot.id() != self.worker.0 {
                let state = slot.published_hash_state();
                if state != 0 {
                    streams.push(state);
                }
            }
        }
        md.u64(streams.len() as u64);
        streams.iter().for_each(|w| md.u64(*w));
        let imm = shared.classes.immediates();
        for c in [imm.small_integer, imm.character, imm.small_float] {
            md.option(c.map(|c| c.get() as u64));
        }
        md.u64(shared.classes.len() as u64);
        for (_, r) in shared.classes.iter() {
            md.oop(r.name_symbol);
            md.oop(r.class_object);
            md.oop(r.descriptor.unwrap_or(Oop::NULL));
            md.option(r.superclass.map(|c| c.get() as u64));
            md.u64(r.format as u64);
            md.u64(matches!(r.branch, Branch::Value) as u64);
            md.u64(r.instance_size as u64);
        }
        md.u64(persisted.len() as u64);
        persisted.iter().for_each(|o| md.oop(*o));
        let mut ids: Vec<(Oop, u64)> =
            shared.with_id_table(|ids| ids.iter().map(|(o, id)| (o, id.raw())).collect());
        ids.sort_unstable();
        md.u64(ids.len() as u64);
        for (o, id) in ids {
            md.oop(o);
            md.u64(id);
        }

        let chunks = lock(&shared.chunks).chunks.clone();
        let mut hp = Writer::default();
        hp.u64(chunks.len() as u64);
        for c in &chunks {
            hp.u64(c.start as u64);
            hp.u64(c.top as u64);
        }
        // ADR-027 B.1 (ii): on the reservation's arm one view of the active space's carved words
        // for the walk; every chunk lies below its bump pointer and the world stays stopped.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        for c in &chunks {
            for k in c.start..c.top {
                hp.u64(space.load(k));
            }
        }
        let mut sy = Writer::default();
        sy.u64(0);

        let mut out = Writer::default();
        out.0.extend_from_slice(&MAGIC);
        out.u64(FORMAT_VERSION);
        out.u64(meta.bytecode_version);
        out.u64(shared.config.hash_salt);
        out.0.extend_from_slice(&meta.corpus_content_hash);
        out.u64(meta.flags);
        out.u64(SEGMENTS);
        let mut offset = out.0.len() + 3 * 8 * SEGMENTS as usize;
        for (kind, seg) in [
            (SEGMENT_METADATA, &md),
            (SEGMENT_HEAP, &hp),
            (SEGMENT_SYMBOLS, &sy),
        ] {
            out.u64(kind);
            out.u64(offset as u64);
            out.u64(seg.0.len() as u64);
            offset += seg.0.len();
        }
        for seg in [md, hp, sy] {
            out.0.extend_from_slice(&seg.0);
        }
        out.0
    }

    /// Reads an image and relocates it into a fresh heap at `base`. Truncated, misaligned or
    /// structurally inconsistent images are rejected before anything is relocated. The heap has
    /// one worker slot per saved hash stream; worker 0 is attached.
    pub fn load(bytes: &[u8], base: u64) -> Result<LoadedImage, ImageError> {
        Heap::load_with(bytes, base, HeapConfig::default().max_words)
    }

    /// [`Heap::load`] into a heap whose semispaces reserve `max_words` words each (the default
    /// reservation is [`HeapConfig::default`]'s; a smaller one is cheaper to create).
    pub fn load_with(bytes: &[u8], base: u64, max_words: usize) -> Result<LoadedImage, ImageError> {
        Heap::load_configured(
            bytes,
            HeapConfig {
                base,
                max_words,
                ..HeapConfig::default()
            },
        )
    }

    /// [`Heap::load`] into a heap made as `config` says — its base, reservation, initial
    /// threshold, ceiling or fixed heap ([`HeapConfig::ceiling_words`],
    /// [`HeapConfig::fixed_words`]; ADR-032 E.8), rule clock and, on Windows, its semispaces' kind
    /// (`HeapConfig::zeroed_semispaces`; ADR-027 B.2, the owner's decision D62) —, the hash salt,
    /// the ID key and the worker slots being the image's. Every session opens through it.
    ///
    /// The logical threshold is today's (ADR-032 E.5), `max(capacity, 2 × the image's live
    /// words)` at most the threshold's bound (half the ceiling, or the reservation), placed above
    /// the copy's top; under a fixed heap the fixed heap. An image the bound leaves no room is
    /// [`ImageError::BelowHeapLimit`]; a reservation the system refuses is
    /// [`ImageError::ReservationRefused`].
    pub fn load_configured(bytes: &[u8], config: HeapConfig) -> Result<LoadedImage, ImageError> {
        // ADR-033 stage C, H.1 (the review of slice WS-FC1, m2): the whole load's time, beside the
        // region's own, for `RuntimeDiagnostics frozenCode`.
        let load_started = std::time::Instant::now();
        let base = config.base;
        assert!(
            base != 0 && base & 7 == 0,
            "a heap base is a non-zero multiple of 8"
        );
        // ADR-033 stage C (G.2; the review of slice WS-FC1, m1): the region lies two strides above
        // the heap's base, where the address test finds it by masking a semispace's base down to
        // `2·SPACE_STRIDE`; a heap that forms it has its base aligned so (the default base is).
        assert!(
            !config.frozen || base & (2 * SPACE_STRIDE - 1) == 0,
            "a heap that forms the frozen code region has its base aligned to 2·SPACE_STRIDE \
             (ADR-033 G.2): {base:#x} is not"
        );
        let mut r = Reader { bytes, pos: 0 };
        if r.take(8)? != MAGIC {
            return Err(ImageError::BadMagic);
        }
        let version = r.u64()?;
        if version != FORMAT_VERSION {
            return Err(ImageError::UnsupportedVersion(version));
        }
        let bytecode_version = r.u64()?;
        let hash_salt = r.u64()?;
        let corpus_content_hash: [u8; 32] = r.take(32)?.try_into().expect("32 bytes");
        let flags = r.u64()?;
        let meta = ImageMeta {
            bytecode_version,
            corpus_content_hash,
            flags,
        };
        let segments = r.u64()?;
        if !(SEGMENTS..=64).contains(&segments) {
            return Err(ImageError::Corrupt("segment count"));
        }
        let mut found: [Option<std::ops::Range<usize>>; 3] = [const { None }; 3];
        let mut end = r.pos + 3 * 8 * segments as usize;
        for _ in 0..segments {
            let (kind, offset, length) = (r.u64()?, r.u64()?, r.u64()?);
            let range = usize::try_from(offset)
                .ok()
                .zip(usize::try_from(length).ok())
                .and_then(|(o, l)| o.checked_add(l).map(|end| o..end))
                .ok_or(ImageError::Corrupt("segment range"))?;
            if range.start % 8 != 0 || range.end > bytes.len() {
                return Err(if range.end > bytes.len() {
                    ImageError::Truncated
                } else {
                    ImageError::Corrupt("segment misaligned")
                });
            }
            end = end.max(range.end);
            if (1..=SEGMENTS).contains(&kind) {
                found[kind as usize - 1] = Some(range);
            }
        }
        if end != bytes.len() {
            return Err(ImageError::Corrupt("trailing bytes"));
        }
        let [Some(md), Some(hp), Some(_sy)] = found else {
            return Err(ImageError::Corrupt("missing segment"));
        };

        // Protected metadata.
        let mut r = Reader {
            bytes: &bytes[md],
            pos: 0,
        };
        let saved_base = r.u64()?;
        if saved_base == 0 || saved_base & 7 != 0 {
            return Err(ImageError::Corrupt("saved base"));
        }
        let (nil, image_root) = (r.oop()?, r.oop()?);
        let (id_next, id_key) = (r.u64()?, r.u64()?);
        if id_next > mt_core::ObjectId::COUNTER_LIMIT {
            return Err(ImageError::Corrupt("ID high-water mark"));
        }
        let mut streams = Vec::new();
        for _ in 0..r.count(1)? {
            let state = r.u64()?;
            if state == 0 {
                return Err(ImageError::Corrupt("hash stream state"));
            }
            streams.push(state);
        }
        if streams.is_empty() {
            return Err(ImageError::Corrupt("no workers"));
        }
        let classes = ClassTable::default();
        let immediates = ImmediateClasses {
            small_integer: r.class_index()?,
            character: r.class_index()?,
            small_float: r.class_index()?,
        };
        classes.set_immediates(immediates);
        for _ in 0..r.count(7)? {
            let (name_symbol, class_object, descriptor) = (r.oop()?, r.oop()?, r.oop()?);
            let superclass = r.class_index()?;
            let format = u8::try_from(r.u64()?)
                .ok()
                .and_then(Format::from_u8)
                .ok_or(ImageError::Corrupt("class format"))?;
            let branch = match r.u64()? {
                0 => Branch::Identity,
                1 => Branch::Value,
                _ => return Err(ImageError::Corrupt("class branch")),
            };
            let instance_size =
                u32::try_from(r.u64()?).map_err(|_| ImageError::Corrupt("instance size"))?;
            let record = ClassRecord {
                name_symbol,
                class_object,
                format,
                branch,
                instance_size,
                superclass,
                descriptor: (!descriptor.is_null()).then_some(descriptor),
            };
            classes
                .define(record)
                .map_err(|_| ImageError::Corrupt("class table full"))?;
        }
        let mut persisted = RootSet::new();
        for _ in 0..r.count(1)? {
            persisted.push(r.oop()?);
        }
        let mut ids = IdTable::default();
        for _ in 0..r.count(2)? {
            let (o, id) = (r.oop()?, r.u64()?);
            if !ids.insert(o, mt_core::ObjectId::from_raw(id)) {
                return Err(ImageError::Corrupt("duplicate IdTable key"));
            }
        }
        r.done()?;

        // Heap: chunk directory, then the words of every chunk.
        let mut r = Reader {
            bytes: &bytes[hp],
            pos: 0,
        };
        let mut chunks = Vec::new();
        let mut total = 0usize;
        for _ in 0..r.count(2)? {
            let (start, top) = (r.u64()?, r.u64()?);
            let (start, top) = usize::try_from(start)
                .ok()
                .zip(usize::try_from(top).ok())
                .ok_or(ImageError::Corrupt("chunk range"))?;
            let prev_top = chunks.last().map_or(0, |c: &Chunk| c.top);
            if start < prev_top || top < start || start - prev_top > CHUNK_WORDS {
                return Err(ImageError::Corrupt("chunk directory"));
            }
            total = total
                .checked_add(top - start)
                .ok_or(ImageError::Corrupt("chunk range"))?;
            chunks.push(Chunk {
                start,
                end: top,
                top,
                attempt: None,
                discarded: false,
            });
        }
        if total != r.remaining_words() || r.remaining_words() * 8 != r.bytes.len() - r.pos {
            return Err(ImageError::Corrupt("heap segment length"));
        }
        let used = chunks.last().map_or(0, |c| c.top);
        if (used as u64).saturating_mul(8) >= SPACE_STRIDE
            || saved_base.checked_add(used as u64 * 8).is_none()
        {
            return Err(ImageError::Corrupt("heap too large"));
        }
        // The from-space's words, zero between the chunks: off Windows a fresh mapping returned
        // when the load's copy is done (D130; slice WS-K30), decoded into in place.
        let mut loaded = crate::space::loader_words(used);
        let words = crate::space::words_mut(&mut loaded);
        for c in &chunks {
            for w in &mut words[c.start..c.top] {
                *w = r.u64()?;
            }
        }
        r.done()?;

        let mut class_oops = Vec::new();
        classes.trace(&mut |o| class_oops.push(*o));
        let roots = [nil, image_root]
            .into_iter()
            .chain(class_oops)
            .chain(persisted.iter().copied());
        validate(
            words, &chunks, saved_base, nil, image_root, &classes, roots, &ids, hash_salt,
        )?;

        let config = HeapConfig {
            hash_salt,
            id_key,
            workers: streams.len() as u32,
            ..config
        };
        if used >= config.max_words {
            return Err(match below(&config, used, 0) {
                Some(error) => error,
                None => ImageError::Corrupt("heap larger than the reservation"),
            });
        }
        // ADR-033 stage C (G.1; slice WS-FC1, where `HeapConfig::frozen` asks): the rule's
        // selection over the saved words laid out in a region of its own, each selected object's
        // from-space header a forwarding one to it, handed to the heap made next on this thread.
        let from = Space::loaded(saved_base, loaded, used);
        let formed = config.frozen.then(|| {
            // The region's own cost (H.1; the review's m2): the rule's walk and the layout here,
            // the outward list and the `IdTable`'s region entries after the copy.
            let started = std::time::Instant::now();
            let crate::frozen::region::Formed {
                space,
                slots,
                starts,
                rule,
            } = crate::frozen::region::form(
                &from,
                used,
                &chunks,
                nil,
                image_root,
                &classes,
                crate::frozen::region::base_of(config.base),
            );
            crate::frozen::region::set_pending(space);
            (slots, starts, rule, started.elapsed())
        });
        // G.2: a ceiling and a fixed heap count the region's words once — the heap's constructor
        // sets `region_words` from the region it takes.
        let shared =
            SharedHeap::try_new(config).map_err(|refused| ImageError::ReservationRefused {
                bytes: refused.bytes,
            });
        // ADR-033 stage C (G.1): a refused heap leaves no region pending on the thread.
        if shared.is_err() {
            crate::frozen::region::drop_pending();
        }
        let shared = shared?;
        shared.set_nil(nil);
        shared.set_image_root(image_root);
        for (_, record) in classes.iter() {
            shared
                .classes
                .define(record)
                .map_err(|_| ImageError::Corrupt("class table full"))?;
        }
        shared.classes.set_immediates(immediates);
        *lock(&shared.idgen) = IdGenerator::restore(id_next, id_key);
        for (i, state) in streams.iter().enumerate().skip(1) {
            if let Some(slot) = shared.worker_slot_of(WorkerId(i as u32)) {
                slot.detach(*state);
            }
        }
        // Relocation: the saved words are the from-space of one copy into the active space, which
        // takes no tag census (ADR-022 J row 5: the session's first collection takes one) and
        // holds every weak object strongly but the runtime's tables and every ephemeron strongly
        // (ADR-023 D.6: the save cleared what nothing reached, and no attempt or lend exists yet).
        // The saved words stay in the loader's own (`loader_words`); on Windows the copy commits
        // the active space up to the saved words and its chunks' tails before anything moves, and
        // a refusal is the process's out-of-memory report (ADR-024 B.6; `Space::commit_for_copy`).
        // The copy runs at one thread, as the save's did (ADR-032 A.2, C.4), so that the restored
        // heap lays its objects out as the saved one did.
        // ADR-033 stage C (G.3): every oop slot of the region a root of the load's copy, which
        // relocates it in place — a selected object answered at its region address by its
        // forwarding header, any other copied —; then the outward list, the region's slots that
        // refer out of it, and the `IdTable`'s entries of the region's objects, whose keys the
        // copy did not see.
        let collected = {
            let empty = crate::frozen::region::LoadSlots { slots: Vec::new() };
            let slots = formed.as_ref().map_or(&empty, |(slots, _, _, _)| slots);
            let mut region_roots = slots.roots(shared.region_space());
            let mut collected = shared.copy(
                &from,
                shared.active_space(),
                &chunks,
                &ids,
                &mut [&mut persisted, &mut region_roots],
                &[],
                &mut crate::census::TagCensus::new(),
                crate::gc::WeakPolicySource::Load,
                1,
                None,
                #[cfg(feature = "gc-log")]
                std::time::Instant::now(),
            );
            if let Some((slots, starts, rule, walked)) = formed {
                let started = std::time::Instant::now();
                let region = shared.region_space();
                for (o, id) in ids.iter() {
                    let h0 = Header0::from_raw(from.load(from.index(o)));
                    if let Some(addr) = h0.forwarding_address()
                        && region.covers(addr)
                    {
                        collected.ids.insert(Oop::from_address(addr), id);
                    }
                }
                let state = shared.region_state();
                let outward = slots.outward(region);
                // ADR-033 stage C (test build `frozen-verify`, G.8): the seeded defect of an
                // outward slot left out of the list.
                #[cfg(feature = "frozen-verify")]
                let outward = if crate::frozen::region::defect()
                    == Some(crate::frozen::region::Defect::Outward)
                {
                    outward[1..].into()
                } else {
                    outward
                };
                *lock(&state.outward) = outward;
                *lock(&state.starts) = starts.into_boxed_slice();
                // ADR-033 H.9 (slice WS-FC3): the rule's classes, which a re-form's fold-in takes
                // again.
                if let Some(rule) = rule {
                    let _ = state.rule.set(rule);
                }
                state.form_ns.store(
                    u64::try_from((walked + started.elapsed()).as_nanos()).unwrap_or(u64::MAX),
                    Ordering::Relaxed,
                );
                #[cfg(feature = "frozen-verify")]
                {
                    *lock(&state.snapshot) = Some(crate::verify::Snapshot::of(region));
                    state
                        .table_symbols
                        .store(shared.region_table_symbols(), Ordering::Relaxed);
                }
            }
            collected
        };
        lock(&shared.chunks).replace(collected.chunks);
        *lock(&shared.ids) = collected.ids;
        // ADR-023 D.4: no holder names ephemeron roots among the persisted roots, but the
        // relocation settles any it took, as every collection does.
        collected.ephemeron_roots.settle();
        let top = shared.active_space().top();
        // ADR-033 B.5, B.8: the load's range form over the loaded words, which records nothing (no
        // young object exists at load); in the test build `barrier-verify` the first interval's
        // snapshot.
        shared.loaded_range(0, top);
        // ADR-033 stage C (measuring build `frozen-census`; slice WS-Z5): the rule's selection over
        // the relocated image, followed through the session's collections.
        #[cfg(feature = "frozen-census")]
        crate::frozen::census::loaded(
            shared.active_space(),
            shared.spaces[0].base,
            &lock(&shared.chunks).chunks,
            shared.nil(),
            shared.image_root(),
            &shared.classes,
            shared.config.region_words,
        );
        // ADR-032 C.3: the image's live words, exactly, and the copy's chunk tails above them.
        let live = usize::try_from(collected.live_words).unwrap_or(usize::MAX);
        // ADR-032 E.5, E.8: today's threshold after the load, at most the bound; a fixed heap is
        // the logical threshold from the start. The bound must leave the image room. ADR-034 B.1,
        // B.2, B.3, C.3 (the review's m6; slices WS-RC2, WS-RC2d): under a ceiling the bound is
        // `never`'s C/2, and C′ under `always` and, since the administrator's decision D116, under
        // `auto` — which loads already switched where the load's threshold or the image passes
        // the copying bound, its pages a compacting heap's and its first full collection
        // compacting where B.2's test fails —, so that a ceiling under a compacting setting is
        // refused only below the image and its side tables, about 1.02 times the image.
        let config = &shared.config;
        let bound = if config.fixed_words.is_some()
            || config.ceiling_words.is_none()
            || !config.compaction.bound_is_compacting()
        {
            config.bound_words()
        } else {
            shared.compacting_bound()
        };
        if shared.config.held() && top >= bound {
            // The region's words counted once in what the image needs, as the bound counts them
            // (ADR-033 G.2; slice WS-FC2b): `top` is the semispace's alone where the load formed
            // the region.
            return Err(
                below(&shared.config, top, shared.config.region_words).expect("a held heap")
            );
        }

        // ADR-033 stage C (G.2): a fixed heap less the frozen region's words.
        let fixed_words = shared
            .config
            .fixed_words
            .map(|f| f.saturating_sub(shared.config.region_words));
        // ADR-033 stage C (G.2; the review's M1): E.5's threshold as the base places it over the
        // live words and the region's together, the region's words then taken off the index of a
        // semispace that holds the live words alone, so that the first collection falls a budget
        // of the base's above the load, as every later one does.
        let capacity = {
            let extra = crate::frozen::region::floor_extra(shared.config.region_words);
            match fixed_words {
                Some(fixed) => fixed,
                None => shared
                    .capacity_words()
                    .max(live.saturating_add(extra).saturating_mul(2))
                    .saturating_sub(extra)
                    .max(live)
                    .min(bound),
            }
        };
        // ADR-033 D.2 (measuring builds `gc-log` and `gc-census`; slice WS-Z1): with the nursery
        // knob the first collection falls B_Y words above the load's top as every later one does.
        #[cfg(any(feature = "gc-log", feature = "gc-census"))]
        let capacity = crate::nursery::budget(0).map_or(capacity, |budget| {
            live.saturating_add(budget.min(bound.saturating_sub(live)))
        });
        let switched = config.compaction.tests_the_copy()
            && config.ceiling_words.is_some()
            && config.fixed_words.is_none()
            && {
                let copying = shared.copying_bound(top.saturating_sub(live), live);
                capacity > copying || top >= copying
            };
        shared.place_threshold(capacity, top.saturating_sub(live), bound);
        shared.note_live(live);
        shared.rule.loaded(
            &shared.config,
            capacity,
            live,
            top,
            shared.active.load(Ordering::Acquire),
            switched,
        );
        // B.2 (the review's n1): a heap loaded switched counts the switch.
        if switched {
            lock(&shared.stats).compaction_switches += 1;
        }
        // ADR-033 stage C: the region's report line, and in the test build its seeded defect of an
        // outward slot left out of the list (G.8).
        {
            shared.region_state().load_ns.store(
                u64::try_from(load_started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                Ordering::Relaxed,
            );
            crate::frozen::region::note(shared.region_space(), shared.region_state());
        }
        let mut heap = shared.attach(WorkerId(0));
        heap.state = WorkerState::restore(streams[0]);
        Ok(LoadedImage {
            heap,
            roots: persisted.oops,
            meta,
        })
    }
}

/// The usage error of a ceiling or a fixed heap that leaves an image of `words` words no room
/// (ADR-031 J.2, ADR-032 E.8), in the option's unit: a ceiling counts both semispaces, so the image
/// needs twice its words there under `never`, and under every other setting its words and their
/// side tables (ADR-034 C.3: about 1.02 times them); `None` for a heap with neither. `region` is
/// the frozen code region's words where the load formed it (ADR-033 G.2), `words` then the
/// semispace's alone: counted once beside them, as the bounds count it (slice WS-FC2b: the figure
/// named the semispace's words alone, 1 MiB for an image of 17); 0 before the load forms it.
fn below(config: &HeapConfig, words: usize, region: usize) -> Option<ImageError> {
    let bytes = |words: usize| (words as u64).saturating_mul(8);
    let region = bytes(region);
    match (config.fixed_words, config.ceiling_words) {
        (Some(fixed), _) => Some(ImageError::BelowHeapLimit {
            limit_bytes: bytes(fixed),
            image_bytes: bytes(words).saturating_add(region),
            fixed: true,
        }),
        // Twice the image under `never`, and where a semispace reserves half the ceiling alone —
        // `--zeroed-semispaces` since the administrator's decision D125 (ADR-034 C.4, C.6), whose
        // bound is C/2 under every setting (WS-RC4's review, m4) —; else the image and its side
        // tables (ADR-034 C.3).
        (None, Some(ceiling)) => Some(ImageError::BelowHeapLimit {
            limit_bytes: bytes(ceiling),
            image_bytes: if config.compaction == crate::Compaction::Never
                || config.max_words.saturating_mul(2) <= ceiling
            {
                bytes(words).saturating_mul(2)
            } else {
                bytes(words.saturating_add(crate::gc::side_table_words(config, words)))
            }
            .saturating_add(region),
            fixed: false,
        }),
        (None, None) => None,
    }
}

/// Whether the first `len` bytes held by the little-endian `body` words are all ASCII (below
/// 0x80), a word at a time; the bytes past `len` are not looked at.
fn all_ascii(body: &[u64], len: usize) -> bool {
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let (full, rest) = (len / 8, len % 8);
    body[..full].iter().all(|w| w & HIGH == 0)
        && (rest == 0 || body[full] & HIGH & ((1u64 << (8 * rest)) - 1) == 0)
}

/// Structural validation of a loaded heap before relocation: every chunk is a sequence of
/// well-formed objects, every reference (in pointer objects, roots and the `IdTable`) points at
/// an object start, no deferred reference exists, HAS_ID agrees with the `IdTable`, every
/// REFERENCE_FREE mark (ADR-016 §2) sits on a completed value whose slots keep it reference-free
/// — immediates, `nil` or marked values — so a hand-made or corrupted image cannot let the
/// boundary engine skip the walk over an identity reference, and every object of the ASCII kind
/// (`variableByteAscii`, ADR-021 E.4 b) is a completed value whose bytes are all ASCII — checked
/// a word at a time —, so that none can make `String >> at:` answer a byte of a longer character.
/// A completed byte value of the plain kind is valid whatever its bytes: an image of layout 8 or
/// a value with other bytes. An ephemeron (format kind 5, ADR-023 D.1, D.6) is validated as a
/// pointer object — every slot a reference to an object start, an immediate or `nil` — and must be
/// in the identity branch, since it is never a value's; and no header carries the collector's
/// bits, the forwarding bit or the GC mark, which a copy writes in its from-space only. Since slice
/// WS-K93 (the administrator's decision D190 (2)) no object of the well-known classes of nil, true
/// and false is any but nil, true or false. Since slice WS-S1 the image's symbol table is what
/// every probe relies on ([`crate::symbols::validate`]; ADR-038 B), and every completed Symbol, in
/// the table or not, has a UTF-8 name and that name's hash ([`crate::symbols::validate_symbol`]).
/// Since slice WS-M1 every method dictionary is what every lookup relies on
/// ([`crate::method_dictionary::validate_loaded`]; ADR-039 E.1). No cell of a shared storage is
/// held (ADR-019 D.6): whoever met it would wait for a release that nobody makes. A binding's
/// orec, the other one an image carries, is not looked at, since a binding has no class of its own.
#[allow(clippy::too_many_arguments)]
fn validate(
    words: &[u64],
    chunks: &[Chunk],
    base: u64,
    nil: Oop,
    image_root: Oop,
    classes: &ClassTable,
    roots: impl Iterator<Item = Oop>,
    ids: &IdTable,
    hash_salt: u64,
) -> Result<(), ImageError> {
    let mut starts = vec![false; words.len()];
    let mut objects_with_id = 0usize;
    for c in chunks {
        let mut i = c.start;
        while i < c.top {
            let shape = shape_at(words, i).ok_or(ImageError::Corrupt("object header"))?;
            if Header0::from_raw(words[i]).forwarded() {
                return Err(ImageError::Corrupt("forwarded object in image"));
            }
            // The GC mark bit is the copy's own, set only on a from-space key that deferred
            // ephemerons wait on (ADR-023 D.1): the copy that relocates the image reads such a
            // key's H1 as the list of its waiters, so no saved header may carry it.
            if Header0::from_raw(words[i]).gc_mark() {
                return Err(ImageError::Corrupt("collector mark on an object in image"));
            }
            let n = shape.total_words();
            if i + n > c.top {
                return Err(ImageError::Corrupt("object crosses its chunk"));
            }
            starts[i] = true;
            if shape.header.has_id() {
                objects_with_id += 1;
            }
            i += n;
        }
    }
    let index_of = |o: Oop| -> Option<usize> {
        if !o.is_reference() || o.raw() < base {
            return None;
        }
        Some(((o.raw() - base) >> 3) as usize).filter(|&i| i < words.len() && starts[i])
    };
    let check = |o: Oop, what: &'static str| -> Result<(), ImageError> {
        if o.is_deferred() {
            return Err(ImageError::Corrupt("deferred reference in image"));
        }
        if o.is_reference() && index_of(o).is_none() {
            return Err(ImageError::Corrupt(what));
        }
        Ok(())
    };
    // The administrator's decision D190 (2): nil, true and false are the one instance of their
    // class each — the `== nil` fast paths answer false for every other reference on that ground,
    // and `basicNew`, `fromFields:` and the copies never make a second —, so an image that carries
    // another object of one of the three classes is refused. The classes are the special-objects
    // array's (the image root) well-known entries `UNDEFINED_OBJECT`, `TRUE_CLASS` and
    // `FALSE_CLASS`, as `Interpreter::is_singleton_class` names them; their one instance is the
    // metadata's nil and the array's `TRUE` and `FALSE`. An image whose root holds no such entry (a
    // test heap's) has nothing to check.
    let slot_of = |o: Oop, k: usize| -> Option<Oop> {
        let i = index_of(o)?;
        let shape = shape_at(words, i)?;
        (shape.format == Format::Pointers && k < shape.len)
            .then(|| Oop::from_raw(words[i + shape.body_offset + k]))
    };
    let well_known = |k: usize| -> Option<ClassIndex> {
        let class = slot_of(slot_of(image_root, special_objects::WELL_KNOWN_CLASSES)?, k)?;
        classes
            .iter()
            .find(|(_, r)| class.is_reference() && r.class_object == class)
            .map(|(i, _)| i)
    };
    let singletons: Vec<(ClassIndex, Oop)> = [
        (well_known_classes::UNDEFINED_OBJECT, Some(nil)),
        (
            well_known_classes::TRUE_CLASS,
            slot_of(image_root, special_objects::TRUE),
        ),
        (
            well_known_classes::FALSE_CLASS,
            slot_of(image_root, special_objects::FALSE),
        ),
    ]
    .into_iter()
    .filter_map(|(k, one)| Some((well_known(k)?, one?)))
    .collect();
    for c in chunks {
        let mut i = c.start;
        while i < c.top {
            let shape = shape_at(words, i).expect("validated above");
            if shape.format.holds_oops() {
                for &w in &words[i + shape.body_offset..i + shape.total_words()] {
                    check(Oop::from_raw(w), "dangling slot reference")?;
                }
            }
            let class = shape.header.class_index();
            if singletons
                .iter()
                .any(|&(c, o)| c == class && index_of(o) != Some(i))
            {
                // D190.
                return Err(ImageError::Corrupt(
                    "a second instance of nil's, true's or false's class",
                ));
            }
            i += shape.total_words();
        }
    }
    // The reference-free marks (every reference was checked above, so `index_of` succeeds).
    let marked = |o: Oop| -> bool {
        match o.kind() {
            OopKind::SmallInteger | OopKind::Character | OopKind::SmallFloat => true,
            OopKind::Reference => {
                o == nil
                    || index_of(o).is_some_and(|k| Header0::from_raw(words[k]).reference_free())
            }
            OopKind::Null | OopKind::Deferred => false,
        }
    };
    let symbol_class = well_known(well_known_classes::SYMBOL);
    let storage_class = well_known(well_known_classes::SHARED_STORAGE);
    let mut name = Vec::new();
    for c in chunks {
        let mut i = c.start;
        while i < c.top {
            let shape = shape_at(words, i).expect("validated above");
            let h0 = shape.header;
            if h0.reference_free() {
                let sound = h0.completed()
                    && h0.branch() == Branch::Value
                    && match shape.format {
                        Format::Bytes | Format::Words => true,
                        Format::Pointers => words[i + shape.body_offset..i + shape.total_words()]
                            .iter()
                            .all(|&w| marked(Oop::from_raw(w))),
                        Format::CompiledCode | Format::Weak | Format::Ephemeron => false,
                    };
                if !sound {
                    return Err(ImageError::Corrupt(
                        "reference-free mark on an object that is not a reference-free value",
                    ));
                }
            }
            // D205 (slice WS-PF6; RV-PF6's finding 4): RESIZED marks an identity object
            // `basicResize:` shrank — never a value, which the primitive refuses, and never
            // region 0's (tag 2, the one shared tag an image carries: the save carries no shared
            // region), which it refuses too, so that a shared read reads every byte —, whose
            // dropped tail holds a valid logical length (`resized_len`, the heap's own rule).
            if h0.resized() {
                let body = &words[i + shape.body_offset..i + shape.total_words()];
                if h0.branch() != Branch::Identity
                    || h0.completed()
                    || Header1::from_raw(words[i + 1]).tag().0 == mt_core::layout::IMAGE_SHARED_TAG
                    || crate::resized_len(|k| body[k], shape.format, shape.len).is_none()
                {
                    return Err(ImageError::Corrupt(
                        "RESIZED on an object without a valid logical length",
                    ));
                }
            }
            // ADR-023 D.1 (slice WS-W2.2): an ephemeron is an identity object the collector
            // writes, never a value's — completion refuses it, and so does the loader.
            if shape.format == Format::Ephemeron && h0.branch() == Branch::Value {
                return Err(ImageError::Corrupt("an ephemeron in the value branch"));
            }
            // ADR-T01 D.1 (the decision T10; slice tessera-hood-standin): REMOTE only on a
            // stand-in's shape — an identity byte object of the stand-in's size, not completed, not
            // RESIZED (its body is whole: `basicResize:` refuses tag 1), of tag 1 —, so that a hand-made image cannot route another object's sends to the
            // stand-ins' protocol or make `==` compare its words as an OID.
            if h0.remote()
                && !(h0.branch() == Branch::Identity
                    && !h0.completed()
                    && !h0.resized()
                    && shape.format == Format::Bytes
                    && shape.len == mt_core::layout::stand_in::SIZE
                    && mt_core::Header1::from_raw(words[i + 1]).tag() == mt_core::Tag::VALUE)
            {
                return Err(ImageError::Corrupt(
                    "REMOTE on an object that is not a stand-in",
                ));
            }
            if h0.ascii()
                && !(h0.completed()
                    && h0.branch() == Branch::Value
                    && all_ascii(
                        &words[i + shape.body_offset..i + shape.total_words()],
                        shape.len,
                    ))
            {
                return Err(ImageError::Corrupt(
                    "ASCII kind on an object that is not an all-ASCII byte value",
                ));
            }
            // ADR-038 B (RV-S1's finding 3): every completed Symbol, interned or a program's copy.
            if symbol_class == Some(h0.class_index()) && h0.completed() {
                crate::symbols::validate_symbol(words, i, &shape, hash_salt, &mut name)?;
            }
            // ADR-019 D.6: a save finds no cell held, and nobody could release one that is. Nor does
            // it find one lent (ADR-005, contents 3), and nobody could return the grant.
            if storage_class == Some(h0.class_index())
                && shape.format.holds_oops()
                && words[i + shape.body_offset..i + shape.total_words()]
                    .iter()
                    .skip(shared_storage_object::orec_slot(0))
                    .step_by(shared_storage_object::CELL_STRIDE)
                    .any(|&w| {
                        Oop::from_raw(w).small_integer_value().is_some_and(|orec| {
                            orec & shared_storage_object::OREC_STATE_MASK
                                != shared_storage_object::OREC_UNLOCKED
                        })
                    })
            {
                return Err(ImageError::Corrupt(
                    "a held or lent cell of a shared storage",
                ));
            }
            i += shape.total_words();
        }
    }
    for o in roots {
        check(o, "dangling root")?;
    }
    crate::symbols::validate(words, index_of, nil, image_root, symbol_class, hash_salt)?;
    // ADR-039 E.1 (slice WS-M1): every method dictionary of the class table.
    crate::method_dictionary::validate_loaded(
        words,
        base,
        nil,
        classes,
        symbol_class,
        well_known(well_known_classes::COMPILED_METHOD),
    )
    .map_err(ImageError::Corrupt)?;
    if ids.len() != objects_with_id {
        return Err(ImageError::Corrupt("IdTable size disagrees with HAS_ID"));
    }
    for (o, _) in ids.iter() {
        let i = index_of(o).ok_or(ImageError::Corrupt("IdTable key is not an object"))?;
        if !Header0::from_raw(words[i]).has_id() {
            return Err(ImageError::Corrupt("IdTable key without HAS_ID"));
        }
    }
    Ok(())
}
