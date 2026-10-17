//! `.mtimage` save and restore (ADR-005): header, protected-metadata segment, heap segment,
//! symbol-table segment placeholder; little-endian, 8-byte aligned; restored by a copying
//! relocation pass into a fresh heap at the loader's base.

use mt_core::{AttemptId, Branch, ClassIndex, Format, Header0, Oop};

use crate::alloc::WorkerState;
use crate::classes::{ClassRecord, ClassTable, ImmediateClasses};
use crate::ids::{IdGenerator, IdTable};
use crate::space::{CHUNK_WORDS, Chunk, SPACE_STRIDE, Space, shape_at};
use crate::{AllocStats, GcStats, Heap, HeapConfig, RootSet, Roots, Safepoint};

/// The first eight bytes of every image.
pub const MAGIC: [u8; 8] = *b"MTIMAGE\0";
/// Format version written by this crate.
pub const FORMAT_VERSION: u64 = 1;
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
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageError::Truncated => f.write_str("truncated image"),
            ImageError::BadMagic => f.write_str("not a ManyTalk image"),
            ImageError::UnsupportedVersion(v) => write!(f, "unsupported image format version {v}"),
            ImageError::Corrupt(what) => write!(f, "corrupt image: {what}"),
            ImageError::AttemptOpen(a) => write!(f, "cannot save: attempt {} is open", a.0),
        }
    }
}

impl std::error::Error for ImageError {}

/// A restored image.
pub struct LoadedImage {
    /// The heap at the requested base.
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
        let n = usize::try_from(self.u64()?)
            .map_err(|_| ImageError::Corrupt("count exceeds the segment"))?;
        if n.checked_mul(words_each)
            .is_none_or(|w| w > self.remaining_words())
        {
            return Err(ImageError::Corrupt("count exceeds the segment"));
        }
        Ok(n)
    }

    fn option(&mut self) -> Result<Option<u64>, ImageError> {
        self.u64().map(|v| (v != NONE_WORD).then_some(v))
    }

    fn class_index(&mut self) -> Result<Option<ClassIndex>, ImageError> {
        match self.option()? {
            None => Ok(None),
            Some(v) => u32::try_from(v)
                .ok()
                .and_then(ClassIndex::new)
                .map(Some)
                .ok_or(ImageError::Corrupt("class index out of range")),
        }
    }

    fn done(&self) -> Result<(), ImageError> {
        if self.pos == self.bytes.len() {
            Ok(())
        } else {
            Err(ImageError::Corrupt("trailing bytes in segment"))
        }
    }
}

impl Heap {
    /// Writes the image. Refuses while an attempt is open or undecided; otherwise collects first
    /// (so the image holds only live objects and no discarded chunk) and records the oops of
    /// `roots`, in trace order, as the persisted roots that [`Heap::load`] hands back.
    pub fn save(
        &mut self,
        roots: &mut [&mut dyn Roots],
        meta: &ImageMeta,
    ) -> Result<Vec<u8>, ImageError> {
        if let Some(a) = self.open_attempt() {
            return Err(ImageError::AttemptOpen(a));
        }
        self.collect(roots);
        let mut persisted = Vec::new();
        for r in roots.iter_mut() {
            r.trace(&mut |o| persisted.push(*o));
        }

        let mut md = Writer::default();
        md.u64(self.space.base);
        md.oop(self.nil);
        md.oop(self.image_root);
        md.u64(self.idgen.high_water_mark());
        md.u64(self.idgen.key());
        md.u64(self.workers.len() as u64);
        self.workers.iter().for_each(|w| md.u64(w.hash_state()));
        let imm = self.classes.immediates();
        for c in [imm.small_integer, imm.character, imm.small_float] {
            md.option(c.map(|c| c.get() as u64));
        }
        md.u64(self.classes.len() as u64);
        for (_, r) in self.classes.iter() {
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
        let mut ids: Vec<(Oop, u64)> = self.ids.iter().map(|(o, id)| (o, id.raw())).collect();
        ids.sort_unstable();
        md.u64(ids.len() as u64);
        for (o, id) in ids {
            md.oop(o);
            md.u64(id);
        }

        let mut hp = Writer::default();
        hp.u64(self.chunks.len() as u64);
        for c in &self.chunks {
            hp.u64(c.start as u64);
            hp.u64(c.top as u64);
        }
        for c in &self.chunks {
            self.space.words[c.start..c.top]
                .iter()
                .for_each(|w| hp.u64(*w));
        }
        let mut sy = Writer::default();
        sy.u64(0);

        let mut out = Writer::default();
        out.0.extend_from_slice(&MAGIC);
        out.u64(FORMAT_VERSION);
        out.u64(meta.bytecode_version);
        out.u64(self.config.hash_salt);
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
        Ok(out.0)
    }

    /// Reads an image and relocates it into a fresh heap at `base`. Truncated, misaligned or
    /// structurally inconsistent images are rejected before anything is relocated.
    pub fn load(bytes: &[u8], base: u64) -> Result<LoadedImage, ImageError> {
        assert!(
            base != 0 && base & 7 == 0,
            "a heap base is a non-zero multiple of 8"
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
        let mut workers = Vec::new();
        for _ in 0..r.count(1)? {
            let state = r.u64()?;
            if state == 0 {
                return Err(ImageError::Corrupt("hash stream state"));
            }
            workers.push(WorkerState::restore(state));
        }
        if workers.is_empty() {
            return Err(ImageError::Corrupt("no workers"));
        }
        let mut classes = ClassTable::default();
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
        let mut words = vec![0u64; used];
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
        validate(&words, &chunks, saved_base, roots, &ids)?;

        let config = HeapConfig {
            base,
            hash_salt,
            id_key,
            workers: workers.len() as u32,
            ..HeapConfig::default()
        };
        let mut heap = Heap {
            space: Space {
                words,
                base: saved_base,
                top: used,
            },
            spare: Space::new(base, 0),
            chunks,
            safepoint: Safepoint::new(workers.len() as u64),
            workers,
            nil,
            image_root,
            classes,
            ids,
            spare_ids: IdTable::default(),
            idgen: IdGenerator::restore(id_next, id_key),
            stats: GcStats::default(),
            alloc_stats: AllocStats::default(),
            fault: None,
            config,
        };
        heap.collect(&mut [&mut persisted]);
        heap.spare = Space::new(base + SPACE_STRIDE, 0);
        heap.stats = GcStats::default();
        Ok(LoadedImage {
            heap,
            roots: persisted.oops,
            meta,
        })
    }
}

/// Structural validation of a loaded heap before relocation: every chunk is a sequence of
/// well-formed objects, every reference (in pointer objects, roots and the `IdTable`) points at
/// an object start, no deferred reference exists, and HAS_ID agrees with the `IdTable`.
fn validate(
    words: &[u64],
    chunks: &[Chunk],
    base: u64,
    roots: impl Iterator<Item = Oop>,
    ids: &IdTable,
) -> Result<(), ImageError> {
    let mut starts = vec![false; words.len()];
    let mut with_id = 0usize;
    for c in chunks {
        let mut i = c.start;
        while i < c.top {
            let shape = shape_at(words, i).ok_or(ImageError::Corrupt("object header"))?;
            if shape.header.forwarded() || shape.header.gc_mark() {
                return Err(ImageError::Corrupt("collector bits set in a saved header"));
            }
            let n = shape.total_words();
            if n == 0 || i.checked_add(n).is_none_or(|end| end > c.top) {
                return Err(ImageError::Corrupt("object overruns its chunk"));
            }
            starts[i] = true;
            with_id += shape.header.has_id() as usize;
            i += n;
        }
    }
    let check = |o: Oop| -> Result<Option<usize>, ImageError> {
        if o.is_deferred() {
            return Err(ImageError::Corrupt("deferred reference"));
        }
        if !o.is_reference() {
            return Ok(None);
        }
        let i = o
            .raw()
            .checked_sub(base)
            .map(|d| (d >> 3) as usize)
            .filter(|&i| i < words.len() && starts[i]);
        i.map(Some)
            .ok_or(ImageError::Corrupt("reference does not point at an object"))
    };
    for c in chunks {
        let mut i = c.start;
        while i < c.top {
            let shape = shape_at(words, i).expect("validated above");
            if shape.format.holds_oops() {
                for &w in &words[i + shape.body_offset..i + shape.total_words()] {
                    check(Oop::from_raw(w))?;
                }
            }
            i += shape.total_words();
        }
    }
    for o in roots {
        check(o)?;
    }
    if ids.len() != with_id {
        return Err(ImageError::Corrupt("IdTable disagrees with HAS_ID"));
    }
    for (o, _) in ids.iter() {
        let i = check(o)?.ok_or(ImageError::Corrupt("IdTable key is not a reference"))?;
        if !Header0::from_raw(words[i]).has_id() {
            return Err(ImageError::Corrupt("IdTable key without HAS_ID"));
        }
    }
    Ok(())
}
