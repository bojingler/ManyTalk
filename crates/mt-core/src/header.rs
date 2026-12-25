//! The two header words of every heap object (ADR-001, binding) and the H1 ownership tag
//! (ADR-002).

/// Identity or value branch of an object (§1): H0 bit 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Branch {
    /// An identity object (`IdentityObject` subtree).
    Identity,
    /// A value object (`ValueObject` subtree); immutable once completed.
    Value,
}

/// Object format: how the body words are interpreted (H0 bits 8–13).
///
/// The element count in H0's SIZE field is in the unit of the format: oops for the four
/// reference formats, 64-bit words for `Words`, bytes for `Bytes`. The two high bits of the
/// format byte are modifiers, never part of the format value: bit 14
/// (`Header0::REFERENCE_FREE`, ADR-016 §2) marks a completed value without identity references,
/// and bit 15 (`Header0::OVERFLOW_LENGTH`) an object whose element count did not fit the 24-bit
/// SIZE field and is stored in a length word that follows the header.
///
/// Bits 8–13 hold the **format kind**: the six formats' own values, and one kind more,
/// [`Format::BYTES_ASCII_KIND`] (`variableByteAscii`, 33: the `Bytes` kind with the kind's high
/// bit, FORMAT bit 13, set; ADR-021 E.4 b and the ADR-001 amendment of slice WS-A11.3) — a
/// completed byte value whose bytes are all ASCII, written by completion alone.
/// [`Header0::format`] and [`Header0::live_format`] read that kind as `Bytes`, so every reader of
/// the format (the collector, the image, the barrier, the boundary, equality and hashing) treats
/// it as `Bytes` without knowing it; [`Header0::ascii`] tells it apart, for `String >> at:` and
/// `size`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Format {
    /// Every body word is an oop; scanned and relocated by the collector.
    Pointers = 0,
    /// Raw bytes, never scanned.
    Bytes = 1,
    /// Raw 64-bit words, never scanned.
    Words = 2,
    /// A compiled method or block: every body word is an oop (literals); the bytecodes live in
    /// a separate `Bytes` object referenced from a slot. Scanned like `Pointers`.
    CompiledCode = 3,
    /// Every body word is an oop that does not keep its referent alive; cleared when the
    /// referent dies. Since runtime layout version 10 (ADR-023 B.2, D.2; slice WS-W2.1) as the
    /// collector's weak policy treats the object's own H1 tag: the runtime's tables (tag 0)
    /// allocation-weak, region 0, the shared regions, lent storage and an owner inside a
    /// transaction attempt strong for the collection, every other region application-weak — its
    /// identity referents cleared, its values kept (`mt_heap::weak`).
    Weak = 4,
    /// An **ephemeron** (ADR-023 D.1; spec §28.4, §29; slice WS-W2.2, at runtime layout version
    /// 10 beside the weak policy, D.2): every body word is an oop, the first the **key** and the
    /// rest the **value part**, which the object keeps only while its key is reached from
    /// elsewhere than ephemerons' value parts — key and value part cleared to `nil` together once
    /// nothing else reaches the key, so a value that reaches its own key does not keep it. The
    /// collector decides it by its H1 tag as the weak policy decides a weak object (strong in
    /// region 0, a shared region, lent storage and for an owner inside a transaction attempt) and
    /// runs the indexed fixpoint over the others (`mt_heap`'s copier: deferred by its key,
    /// released when the key is copied). Never a value's — completion refuses it — and never
    /// reference-free; no header bit marks it (ADR-006 hook 2's bits: bit 6 became `REMOTE`
    /// with ADR-T01 D.1, bit 7 `RESIZED` with D205; none is left reserved).
    Ephemeron = 5,
}

impl Format {
    /// Every format, in numeric order.
    pub const ALL: [Format; 6] = [
        Format::Pointers,
        Format::Bytes,
        Format::Words,
        Format::CompiledCode,
        Format::Weak,
        Format::Ephemeron,
    ];

    /// The format kind `variableByteAscii` (ADR-021 E.4 b; the ADR-001 amendment of slice
    /// WS-A11.3): FORMAT bits 8–13 of a completed byte value whose bytes are all ASCII hold 33 —
    /// the `Bytes` kind (1) with the kind's high bit (FORMAT bit 13) set —, so that the low five
    /// bits of a kind the heap holds are always its format's ([`Header0::live_format`], the
    /// runtime's decode, with the base's code). Only completion writes it
    /// ([`Header0::with_ascii`], from `mt_heap::SharedHeap::complete_value`), never a reader
    /// (ADR-015 §5.1); [`Format::from_kind`] reads it as [`Format::Bytes`].
    pub const BYTES_ASCII_KIND: u8 = 0b10_0001;

    /// The format with this numeric value, or `None` (the inverse of `format as u8`).
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Format> {
        match v {
            0 => Some(Format::Pointers),
            1 => Some(Format::Bytes),
            2 => Some(Format::Words),
            3 => Some(Format::CompiledCode),
            4 => Some(Format::Weak),
            5 => Some(Format::Ephemeron),
            _ => None,
        }
    }

    /// The format of the format kind `kind` (FORMAT bits 8–13): its own format for the kinds
    /// 0–5, `Bytes` for [`Format::BYTES_ASCII_KIND`] (33), `None` for every other, unassigned,
    /// kind (a corrupt header).
    #[inline]
    pub const fn from_kind(kind: u8) -> Option<Format> {
        if kind == Self::BYTES_ASCII_KIND {
            Some(Format::Bytes)
        } else {
            Format::from_u8(kind)
        }
    }

    /// `true` when the body words are oops that the collector must scan (`Pointers`,
    /// `CompiledCode`, `Weak`, `Ephemeron`) — the weak and ephemeron ones as their policy and
    /// the fixpoint decide (ADR-023 B.2, D.1).
    #[inline]
    pub const fn holds_oops(self) -> bool {
        matches!(
            self,
            Format::Pointers | Format::CompiledCode | Format::Weak | Format::Ephemeron
        )
    }
}

/// A 24-bit index into the class table (H0 bits 16–39).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClassIndex(u32);

impl ClassIndex {
    /// Largest representable index (2²⁴ − 1).
    pub const MAX: u32 = 0xFF_FFFF;

    /// A validated class index, `None` above [`ClassIndex::MAX`].
    pub const fn new(index: u32) -> Option<ClassIndex> {
        if index <= Self::MAX {
            Some(ClassIndex(index))
        } else {
            None
        }
    }

    /// The numeric index.
    #[inline]
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// The 32-bit ownership tag in H1 (ADR-001 LEAF_SUBDIVISION, ADR-002).
///
/// `0` is runtime-protected storage; `1` marks immutable contents — a completed value (no mutable
/// domain, §4.3) or a read-only identity object such as an `asReadOnlyCopy`, a value descriptor or a
/// capture manifest (equality semantics come from the BRANCH bit, not from the tag); any other
/// value is an index into the subdivision table of `mt-authority`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tag(pub u32);

impl Tag {
    /// Runtime-protected storage: only trusted primitives may touch it.
    pub const RUNTIME: Tag = Tag(0);
    /// Immutable contents: reads succeed for every execution, writes fail with `ImmutableError`.
    /// Completed values carry it (set by `complete_value`), and so do read-only identity objects
    /// (read-only Arrays, descriptors, manifests), whose BRANCH bit still says identity.
    pub const VALUE: Tag = Tag(1);
    /// Alias of [`Tag::VALUE`] naming the general meaning of tag 1.
    pub const IMMUTABLE: Tag = Tag(1);
    /// The first tag value that denotes a subdivision.
    pub const FIRST_SUBDIVISION: u32 = 2;

    /// The tag of subdivision `index`; `None` when `index` is one of the two reserved values.
    pub const fn subdivision(index: u32) -> Option<Tag> {
        if index >= Self::FIRST_SUBDIVISION {
            Some(Tag(index))
        } else {
            None
        }
    }

    /// The subdivision index, or `None` for the two reserved tags.
    pub const fn subdivision_index(self) -> Option<u32> {
        if self.0 >= Self::FIRST_SUBDIVISION {
            Some(self.0)
        } else {
            None
        }
    }

    /// `true` for [`Tag::RUNTIME`].
    pub const fn is_runtime(self) -> bool {
        self.0 == 0
    }

    /// `true` for [`Tag::VALUE`] / [`Tag::IMMUTABLE`].
    pub const fn is_value(self) -> bool {
        self.0 == 1
    }

    /// Alias of [`Tag::is_value`].
    pub const fn is_immutable(self) -> bool {
        self.0 == 1
    }
}

/// The first header word (ADR-001).
///
/// | bits | field |
/// |---|---|
/// | 0 | GC mark |
/// | 1 | FORWARDED — the word `& !7` is the forwarding address during a move |
/// | 2 | PINNED |
/// | 3 | BRANCH (0 identity, 1 value) |
/// | 4 | COMPLETED |
/// | 5 | HAS_ID |
/// | 6 | REMOTE — a stand-in of a remote object (ADR-T01 D.1; T10) |
/// | 7 | RESIZED — `basicResize:` shrank the object; its logical length lives in its dropped tail |
/// | 8–15 | FORMAT (8–13 the kind, read as a [`Format`]; 14 REFERENCE_FREE; 15 OVERFLOW_LENGTH) |
/// | 16–39 | CLASS_INDEX |
/// | 40–63 | SIZE (element count; zero with OVERFLOW_LENGTH) |
///
/// **REFERENCE_FREE** (ADR-016 §2, the ADR-001 amendment) is set only on a completed value
/// whose representation holds no identity reference at any depth: every slot an immediate,
/// `nil`, `true`, `false` or itself a reference-free completed value; completed byte and word
/// values qualify. Completion writes it together with COMPLETED
/// (`mt_heap::SharedHeap::complete_value`); nothing clears it; the collector and the image copy
/// it with the header. A clear bit means "not known to be reference-free", so the bit is a
/// conservative cache read by the boundary engine and the failure encoder only.
///
/// **RESIZED** (the administrator's decision D205; slice WS-PF6, round PF's C2; the ADR-001
/// amendment) marks an object `basicResize:` shrank below its physical element count, which SIZE
/// (or the length word) keeps: the heap cannot shrink an object in place. Its logical length is
/// written into the dropped tail — an oop object's last physical slot as a SmallInteger, a word
/// object's last word, a byte object's last byte as the count dropped (or 255 and the length in
/// the eight bytes before it) —, every other dropped element `nil` or zero
/// (`mt_heap::SharedHeap::set_logical_len`). The collector, the local space and the image copy
/// the bit and the tail with the object, so the length follows the object without a table; an
/// object grown back to its physical count clears the bit. Bit 7 was one of ADR-006 hook 2's
/// two reserved barrier bits; bit 6, the other, is the stand-ins' (REMOTE, below), so none is
/// left (ADR-006's note of slice WS-PF6).
///
/// **The ASCII kind** (`variableByteAscii`, [`Format::BYTES_ASCII_KIND`], 33; ADR-021 E.4 b, the
/// ADR-001 amendment of slice WS-A11.3) is the format kind of a completed byte value whose bytes
/// are all ASCII (below 0x80), so that each byte is one character: completion writes it with
/// COMPLETED when it finds the bytes so, and nothing changes it afterwards — a value's bytes
/// never change, and the collector and the image copy the kind with the header. [`format`] and
/// [`live_format`] read it as `Bytes`; [`ascii`] tells it apart. The plain `Bytes` kind on a
/// completed value means "not known to be all ASCII" — a value with other bytes, or one
/// completed before the kind existed —, so the kind is a conservative cache as the mark is, read
/// by `String >> at:` and `size` only.
///
/// **REMOTE** (bit 6; ADR-T01 B.1, D.1, the decision T10, the ADR-001 amendment of slice
/// tessera-hood-standin; runtime layout version 15) marks a **stand-in**: the form a remote
/// object has outside its home. Its CLASS_INDEX names the remote object's own class (a subclass
/// of `RemoteObject`), its branch is identity, its format `Bytes` and its body its own 24 bytes,
/// the OID (16) and the timeline (8, big-endian; `crate::layout::stand_in`); its H1 holds the
/// OID's hash (TESSERA edition 17 R5.4) and tag 1, immutable contents. The `standInNew`
/// primitive alone sets it (`mt_heap::SharedHeap::seal_stand_in`), the collector and the image
/// copy it with the header, and the image loader refuses it on any other shape. A send whose
/// receiver has it looks its selector up in the stand-ins' protocol, `RemoteStandIn`'s own
/// method dictionary, and forwards a miss (`mt_interp`'s `send_at`); the runtime's `==` compares
/// two stand-ins by their bodies and the boundary engine admits one without a walk.
///
/// [`format`]: Header0::format
/// [`live_format`]: Header0::live_format
/// [`ascii`]: Header0::ascii
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct Header0(u64);

impl Header0 {
    /// Bit 0.
    pub const GC_MARK: u64 = 1;
    /// Bit 1.
    pub const FORWARDED: u64 = 1 << 1;
    /// Bit 2.
    pub const PINNED: u64 = 1 << 2;
    /// Bit 3.
    pub const BRANCH: u64 = 1 << 3;
    /// Bit 4.
    pub const COMPLETED: u64 = 1 << 4;
    /// Bit 5.
    pub const HAS_ID: u64 = 1 << 5;
    /// Bit 6: a stand-in of a remote object (ADR-T01 D.1; T10).
    pub const REMOTE: u64 = 1 << 6;
    /// Bit 7: `basicResize:` shrank the object; its logical length lives in its dropped tail
    /// (D205; slice WS-PF6). With [`Header0::REMOTE`] it took ADR-006 hook 2's two reserved
    /// barrier bits; no bit of H0 is left reserved.
    pub const RESIZED: u64 = 1 << 7;
    /// Bit 14: a completed value without identity references at any depth (ADR-016 §2).
    pub const REFERENCE_FREE: u64 = 1 << 14;
    /// Bit 15: the element count lives in a length word after the header.
    pub const OVERFLOW_LENGTH: u64 = 1 << 15;
    /// The receiver's header bits a send acts on before its lookup (`mt-interp`'s
    /// `send_prelude`; ADR-036's notes of slice WS-J1b): on `TESSERA` the stand-in's
    /// [`REMOTE`](Self::REMOTE) (ADR-T01 D.2), none on main before the branch's merge. A receiver
    /// with any of them set is never served by an inline cache — every compiled hit but a super
    /// send's, whose lookup class is its site's, tests its receiver's H0 against this mask (a test emitted only while the mask is not 0), and the
    /// cache's fill records no such receiver —, so that whatever `send_prelude` does with it (a
    /// stand-in's lookup in the stand-ins' protocol, its forwarding) is never bypassed. Any
    /// receiver property `send_prelude` acts on must be a bit of this mask.
    pub const SEND_PRELUDE_MASK: u64 = Self::REMOTE;
    /// The bits the collector owns and clears in every copy.
    pub const GC_BITS: u64 = Self::GC_MARK | Self::FORWARDED;
    /// Largest element count the SIZE field holds.
    pub const MAX_SIZE: u32 = 0xFF_FFFF;
    /// The format kind's first bit. The field shifts and masks are public since slice WS-J1a: the
    /// JIT's compiled access check derives its decode from them (ADR-036 B.4), so that a change
    /// of the header changes the compiled check with it.
    pub const FORMAT_SHIFT: u32 = 8;
    /// The format kind: bits 8–13 (64 kinds, seven used — the six formats, the ephemeron's kind 5
    /// among them since slice WS-W2.2, and the ASCII kind of ADR-021 E.4 b; ADR-001's amendments of
    /// ADR-016, of slice WS-A11.3 and of slice WS-W2.2).
    pub const FORMAT_MASK: u64 = 0x3F << Self::FORMAT_SHIFT;
    /// The class index's first bit.
    pub const CLASS_SHIFT: u32 = 16;
    /// The class index: bits 16–39.
    pub const CLASS_MASK: u64 = 0xFF_FFFF << Self::CLASS_SHIFT;
    /// The SIZE field's first bit.
    pub const SIZE_SHIFT: u32 = 40;
    /// The SIZE field: bits 40–63.
    pub const SIZE_MASK: u64 = 0xFF_FFFF << Self::SIZE_SHIFT;

    /// A header with all flag bits clear.
    ///
    /// # Panics
    ///
    /// Panics when `size` exceeds [`Header0::MAX_SIZE`]; use
    /// [`Header0::with_overflow_length`] for larger objects.
    pub const fn new(class: ClassIndex, format: Format, branch: Branch, size: u32) -> Header0 {
        assert!(size <= Self::MAX_SIZE, "SIZE is a 24-bit field");
        let branch_bit = match branch {
            Branch::Identity => 0,
            Branch::Value => Self::BRANCH,
        };
        Header0(
            branch_bit
                | ((format as u64) << Self::FORMAT_SHIFT)
                | ((class.0 as u64) << Self::CLASS_SHIFT)
                | ((size as u64) << Self::SIZE_SHIFT),
        )
    }

    /// Wraps a raw word.
    #[inline]
    pub const fn from_raw(raw: u64) -> Header0 {
        Header0(raw)
    }

    /// The raw word.
    #[inline]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// A forwarding header: FORWARDED set, the new address in the upper 61 bits.
    ///
    /// # Panics
    ///
    /// Panics when `address` is not a non-zero multiple of 8.
    pub const fn forwarding(address: u64) -> Header0 {
        assert!(
            address & 7 == 0 && address != 0,
            "a forwarding address is a non-zero multiple of 8"
        );
        Header0(address | Self::FORWARDED)
    }

    /// The forwarding address when FORWARDED is set, otherwise `None`.
    pub const fn forwarding_address(self) -> Option<u64> {
        if self.0 & Self::FORWARDED != 0 {
            Some(self.0 & !7)
        } else {
            None
        }
    }

    /// GC mark bit.
    pub const fn gc_mark(self) -> bool {
        self.0 & Self::GC_MARK != 0
    }

    /// FORWARDED bit.
    pub const fn forwarded(self) -> bool {
        self.0 & Self::FORWARDED != 0
    }

    /// PINNED bit.
    pub const fn pinned(self) -> bool {
        self.0 & Self::PINNED != 0
    }

    /// The branch (bit 3).
    #[inline]
    pub const fn branch(self) -> Branch {
        if self.0 & Self::BRANCH != 0 {
            Branch::Value
        } else {
            Branch::Identity
        }
    }

    /// COMPLETED bit.
    #[inline]
    pub const fn completed(self) -> bool {
        self.0 & Self::COMPLETED != 0
    }

    /// HAS_ID bit.
    pub const fn has_id(self) -> bool {
        self.0 & Self::HAS_ID != 0
    }

    /// REMOTE bit (ADR-T01 D.1): the object is a stand-in of a remote object.
    #[inline]
    pub const fn remote(self) -> bool {
        self.0 & Self::REMOTE != 0
    }

    /// RESIZED bit (D205): `basicResize:` shrank the object below SIZE.
    pub const fn resized(self) -> bool {
        self.0 & Self::RESIZED != 0
    }

    /// REFERENCE_FREE bit (ADR-016 §2): a completed value without identity references.
    #[inline]
    pub const fn reference_free(self) -> bool {
        self.0 & Self::REFERENCE_FREE != 0
    }

    /// OVERFLOW_LENGTH bit.
    #[inline]
    pub const fn overflow_length(self) -> bool {
        self.0 & Self::OVERFLOW_LENGTH != 0
    }

    /// The format, or `None` for an unassigned format kind (corrupt header): the kind's own
    /// format, and `Bytes` for the ASCII kind ([`Format::from_kind`]). What the image loader
    /// validates every header with; the runtime decodes the headers its heap holds with
    /// [`Header0::live_format`].
    #[inline]
    pub const fn format(self) -> Option<Format> {
        Format::from_kind(self.kind())
    }

    /// The format of a header the heap holds — written by the allocator, by completion or by the
    /// collector's copy, or loaded from an image whose every header [`Header0::format`]
    /// validated —: the format of the kind's low five bits, so that the ASCII kind (33) reads as
    /// `Bytes` with exactly the code the five formats alone decoded with (ADR-021 E.4 b: mapping
    /// a sixth kind value onto `Bytes` instead cost every slot access's decode some five
    /// instructions, C.1's `Plain` loop 3 %). The same answer as `format` for every assigned
    /// kind and `None` for the kinds 6–31 — the ephemeron's kind 5 (ADR-023 D.1) is a format of
    /// its own, so its decode is the same bounds test with a bound one higher —; the unassigned
    /// kinds 32 and 34–37, which no header of a heap holds, would read as their low bits' format
    /// — `format` refuses them.
    #[inline]
    pub const fn live_format(self) -> Option<Format> {
        Format::from_u8(((self.0 >> Self::FORMAT_SHIFT) & 0x1F) as u8)
    }

    /// The format kind, FORMAT bits 8–13 (0–5 the formats, [`Format::BYTES_ASCII_KIND`] 33, the
    /// rest unassigned).
    #[inline]
    pub const fn kind(self) -> u8 {
        ((self.0 & Self::FORMAT_MASK) >> Self::FORMAT_SHIFT) as u8
    }

    /// Whether the format kind is `variableByteAscii` ([`Format::BYTES_ASCII_KIND`]; ADR-021 E.4
    /// b): a completed byte value whose bytes completion found all ASCII.
    #[inline]
    pub const fn ascii(self) -> bool {
        self.kind() == Format::BYTES_ASCII_KIND
    }

    /// The class index.
    #[inline]
    pub const fn class_index(self) -> ClassIndex {
        ClassIndex(((self.0 & Self::CLASS_MASK) >> Self::CLASS_SHIFT) as u32)
    }

    /// The SIZE field (element count unless OVERFLOW_LENGTH is set).
    #[inline]
    pub const fn size(self) -> u32 {
        ((self.0 & Self::SIZE_MASK) >> Self::SIZE_SHIFT) as u32
    }

    /// Copy with the given flag bit(s) set or cleared.
    pub const fn with_flag(self, mask: u64, on: bool) -> Header0 {
        if on {
            Header0(self.0 | mask)
        } else {
            Header0(self.0 & !mask)
        }
    }

    /// Copy with GC mark set or cleared.
    pub const fn with_gc_mark(self, on: bool) -> Header0 {
        self.with_flag(Self::GC_MARK, on)
    }

    /// Copy with PINNED set or cleared.
    pub const fn with_pinned(self, on: bool) -> Header0 {
        self.with_flag(Self::PINNED, on)
    }

    /// Copy with COMPLETED set or cleared.
    pub const fn with_completed(self, on: bool) -> Header0 {
        self.with_flag(Self::COMPLETED, on)
    }

    /// Copy with HAS_ID set or cleared.
    pub const fn with_has_id(self, on: bool) -> Header0 {
        self.with_flag(Self::HAS_ID, on)
    }

    /// Copy with REFERENCE_FREE set or cleared (only completion sets it, ADR-016 §2).
    pub const fn with_reference_free(self, on: bool) -> Header0 {
        self.with_flag(Self::REFERENCE_FREE, on)
    }

    /// Copy with the format kind `variableByteAscii` when `on`, the plain `Bytes` kind otherwise
    /// (ADR-021 E.4 b): only completion sets it, on a byte value whose bytes it has just found all
    /// ASCII (`mt_heap::SharedHeap::complete_value`; ADR-015 §5.1, never on a reader's first use).
    /// Every other field and both modifiers are kept.
    ///
    /// # Panics
    ///
    /// Panics when the header's format is not `Bytes`.
    pub const fn with_ascii(self, on: bool) -> Header0 {
        assert!(
            matches!(self.format(), Some(Format::Bytes)),
            "only a byte header takes the ASCII kind"
        );
        let kind = if on {
            Format::BYTES_ASCII_KIND
        } else {
            Format::Bytes as u8
        };
        Header0((self.0 & !Self::FORMAT_MASK) | ((kind as u64) << Self::FORMAT_SHIFT))
    }

    /// Copy with REMOTE set or cleared (ADR-T01 D.1: only `standInNew` sets it, through
    /// `mt_heap::SharedHeap::seal_stand_in`).
    pub const fn with_remote(self, on: bool) -> Header0 {
        self.with_flag(Self::REMOTE, on)
    }

    /// Copy with RESIZED set or cleared (D205).
    pub const fn with_resized(self, on: bool) -> Header0 {
        if on {
            Header0(self.0 | Self::RESIZED)
        } else {
            Header0(self.0 & !Self::RESIZED)
        }
    }

    /// Copy with OVERFLOW_LENGTH set and SIZE cleared: the element count is in the length word.
    pub const fn with_overflow_length(self) -> Header0 {
        Header0((self.0 & !Self::SIZE_MASK) | Self::OVERFLOW_LENGTH)
    }

    /// Copy with the collector's bits ([`Header0::GC_BITS`]) cleared.
    pub const fn without_gc_bits(self) -> Header0 {
        Header0(self.0 & !Self::GC_BITS)
    }

    /// Copy with another class index.
    pub const fn with_class_index(self, class: ClassIndex) -> Header0 {
        Header0((self.0 & !Self::CLASS_MASK) | ((class.0 as u64) << Self::CLASS_SHIFT))
    }

    /// Copy with another SIZE.
    ///
    /// # Panics
    ///
    /// Panics when `size` exceeds [`Header0::MAX_SIZE`].
    pub const fn with_size(self, size: u32) -> Header0 {
        assert!(size <= Self::MAX_SIZE, "SIZE is a 24-bit field");
        Header0((self.0 & !Self::SIZE_MASK) | ((size as u64) << Self::SIZE_SHIFT))
    }
}

impl std::fmt::Debug for Header0 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(a) = self.forwarding_address() {
            return write!(f, "Header0(forwarded to {a:#x})");
        }
        write!(
            f,
            "Header0(class {}, {:?}, {:?}, size {}{}{}{}{}{}{}{}{}{})",
            self.class_index().get(),
            self.format(),
            self.branch(),
            self.size(),
            if self.overflow_length() {
                "+overflow"
            } else {
                ""
            },
            if self.completed() { ", completed" } else { "" },
            if self.reference_free() {
                ", reference-free"
            } else {
                ""
            },
            if self.ascii() { ", ascii" } else { "" },
            if self.has_id() { ", has-id" } else { "" },
            if self.pinned() { ", pinned" } else { "" },
            if self.gc_mark() { ", marked" } else { "" },
            if self.remote() { ", remote" } else { "" },
            if self.resized() { ", resized" } else { "" },
        )
    }
}

/// The second header word (ADR-001): IDENT_HASH in bits 0–31, the ownership [`Tag`] in bits
/// 32–63. Copied verbatim by the collector and by image save/restore.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct Header1(u64);

impl Header1 {
    /// The tag's first bit (bits 32–63; public since slice WS-J1a for the JIT's compiled access
    /// check, ADR-036 B.4).
    pub const TAG_SHIFT: u32 = 32;

    /// A header word from its two fields.
    pub const fn new(ident_hash: u32, tag: Tag) -> Header1 {
        Header1((ident_hash as u64) | ((tag.0 as u64) << Self::TAG_SHIFT))
    }

    /// Wraps a raw word.
    #[inline]
    pub const fn from_raw(raw: u64) -> Header1 {
        Header1(raw)
    }

    /// The raw word.
    #[inline]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// The identity hash (for a completed value: its semantic hash, §1.1).
    #[inline]
    pub const fn ident_hash(self) -> u32 {
        self.0 as u32
    }

    /// The ownership tag.
    #[inline]
    pub const fn tag(self) -> Tag {
        Tag((self.0 >> Self::TAG_SHIFT) as u32)
    }

    /// Copy with another identity hash.
    pub const fn with_ident_hash(self, ident_hash: u32) -> Header1 {
        Header1((self.0 & !0xFFFF_FFFF) | ident_hash as u64)
    }

    /// Copy with another tag.
    pub const fn with_tag(self, tag: Tag) -> Header1 {
        Header1((self.0 & 0xFFFF_FFFF) | ((tag.0 as u64) << Self::TAG_SHIFT))
    }
}

impl std::fmt::Debug for Header1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Header1(hash {:#010x}, tag {})",
            self.ident_hash(),
            self.tag().0
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header0_fields_round_trip_at_their_maxima_without_overlap() {
        let class = ClassIndex::new(ClassIndex::MAX).unwrap();
        for format in Format::ALL {
            for branch in [Branch::Identity, Branch::Value] {
                let h = Header0::new(class, format, branch, Header0::MAX_SIZE);
                assert_eq!(h.class_index(), class);
                assert_eq!(h.format(), Some(format));
                assert_eq!(h.branch(), branch);
                assert_eq!(h.size(), Header0::MAX_SIZE);
                assert!(
                    !h.gc_mark() && !h.forwarded() && !h.pinned() && !h.completed() && !h.has_id()
                );
                assert!(!h.overflow_length() && !h.remote() && !h.resized());
            }
        }
        // Each field alone touches only its own bits.
        let zero = ClassIndex::new(0).unwrap();
        assert_eq!(
            Header0::new(zero, Format::Pointers, Branch::Identity, 0).raw(),
            0
        );
        assert_eq!(
            Header0::new(class, Format::Pointers, Branch::Identity, 0).raw(),
            0xFF_FFFF << 16
        );
        assert_eq!(
            Header0::new(zero, Format::Pointers, Branch::Identity, Header0::MAX_SIZE).raw(),
            0xFF_FFFF << 40
        );
        assert_eq!(
            Header0::new(zero, Format::Weak, Branch::Identity, 0).raw(),
            4 << 8
        );
        assert_eq!(
            Header0::new(zero, Format::Pointers, Branch::Value, 0).raw(),
            1 << 3
        );
        let flags = Header0::from_raw(0)
            .with_gc_mark(true)
            .with_pinned(true)
            .with_completed(true)
            .with_has_id(true)
            .with_remote(true)
            .with_resized(true)
            .with_overflow_length();
        assert_eq!(flags.raw(), 0b1111_0101 | (1 << 15));
        assert!(flags.gc_mark() && flags.pinned() && flags.completed() && flags.has_id());
        assert!(flags.remote());
        assert_eq!(
            (flags.resized(), flags.overflow_length(), flags.size()),
            (true, true, 0)
        );
        assert_eq!(flags.with_resized(false).raw(), flags.raw() & !(1 << 7));
        assert_eq!(
            flags
                .with_gc_mark(false)
                .with_pinned(false)
                .with_completed(false)
                .with_has_id(false)
                .with_remote(false)
                .with_resized(false)
                .raw(),
            1 << 15
        );
        assert_eq!(Header0::MAX_SIZE, ClassIndex::MAX);
        assert_eq!(ClassIndex::new(ClassIndex::MAX + 1), None);
        // ADR-023 D.1 (slice WS-W2.2): kind 5 is the ephemeron's; 6 is the first unassigned.
        assert_eq!(Format::from_u8(5), Some(Format::Ephemeron));
        assert_eq!(
            Header0::new(zero, Format::Ephemeron, Branch::Identity, 0).raw(),
            5 << 8
        );
        assert_eq!(Format::from_u8(6), None);
        assert_eq!(Format::from_u8(0x7F), None);
        assert_eq!(
            Header0::from_raw(0x7F << 8).format(),
            None,
            "unassigned format values read as None"
        );
        assert_eq!(
            Header0::from_raw(Header0::OVERFLOW_LENGTH | (2 << 8)).format(),
            Some(Format::Words),
            "the overflow bit is not part of the format value"
        );
        assert!(
            Format::Pointers.holds_oops()
                && Format::CompiledCode.holds_oops()
                && Format::Weak.holds_oops()
                && Format::Ephemeron.holds_oops()
        );
        assert!(!Format::Bytes.holds_oops() && !Format::Words.holds_oops());
    }

    #[test]
    fn bit_6_is_remote_and_bit_7_is_resized() {
        // ADR-T01 D.1 (T10; the ADR-001 amendment of slice tessera-hood-standin): bit 6 marks a
        // stand-in; D205 (slice WS-PF6): bit 7 a resized object. Neither touches the other or
        // another field, and the collector's copy (`without_gc_bits`) keeps both.
        assert_eq!((Header0::REMOTE, Header0::RESIZED), (1 << 6, 1 << 7));
        assert_eq!((Header0::REMOTE | Header0::RESIZED) & Header0::GC_BITS, 0);
        let class = ClassIndex::new(0xAB_CDEF).unwrap();
        let plain = Header0::new(class, Format::Bytes, Branch::Identity, 24);
        assert!(!plain.remote(), "a fresh header is never a stand-in's");
        let stand_in = plain.with_remote(true);
        assert_eq!(stand_in.raw(), plain.raw() | (1 << 6));
        assert!(stand_in.remote() && !stand_in.resized());
        assert_eq!(
            (
                stand_in.class_index(),
                stand_in.format(),
                stand_in.branch(),
                stand_in.size()
            ),
            (class, Some(Format::Bytes), Branch::Identity, 24)
        );
        assert_eq!(stand_in.with_gc_mark(true).without_gc_bits(), stand_in);
        assert_eq!(stand_in.with_remote(false), plain);
        let resized = plain.with_resized(true);
        assert_eq!(resized.raw(), plain.raw() | (1 << 7));
        assert!(resized.resized() && !resized.remote());
        assert_eq!(resized.with_gc_mark(true).without_gc_bits(), resized);
        assert!(format!("{stand_in:?}").contains(", remote"));
        assert!(!format!("{resized:?}").contains("remote"));
        assert!(!format!("{plain:?}").contains("remote"));
    }

    #[test]
    fn the_reference_free_bit_is_a_format_modifier_not_a_format() {
        // ADR-016 §2, ADR-001 amendment: bit 14 is REFERENCE_FREE, the kind narrows to 8–13.
        assert_eq!(Header0::REFERENCE_FREE, 1 << 14);
        let class = ClassIndex::new(0x1234).unwrap();
        for format in Format::ALL {
            let plain = Header0::new(class, format, Branch::Value, 3);
            assert!(!plain.reference_free(), "a fresh header is never marked");
            let marked = plain.with_completed(true).with_reference_free(true);
            assert!(marked.reference_free() && marked.completed());
            assert_eq!(
                marked.format(),
                Some(format),
                "the mark is not part of the kind"
            );
            assert_eq!(
                (marked.class_index(), marked.size(), marked.branch()),
                (class, 3, Branch::Value)
            );
            assert_eq!(
                marked.with_reference_free(false),
                plain.with_completed(true)
            );
            let both = marked.with_overflow_length();
            assert!(both.reference_free() && both.overflow_length());
            assert_eq!(both.format(), Some(format));
            assert_eq!(marked.with_gc_mark(true).without_gc_bits(), marked);
            assert!(format!("{marked:?}").contains("reference-free"));
        }
        // Kind values 6..=63 but 33 are unassigned: corrupt, whatever the modifiers say (33 is the
        // ASCII kind, `the_ascii_kind_reads_as_bytes_and_is_told_apart`; 5 the ephemeron's since
        // slice WS-W2.2).
        assert_eq!(Header0::from_raw(0x3F << 8).format(), None);
        assert_eq!(Header0::from_raw(6 << 8).format(), None);
        assert_eq!(Header0::from_raw(5 << 8).format(), Some(Format::Ephemeron));
        assert_eq!(
            Header0::from_raw((0x20 << 8) | Header0::REFERENCE_FREE).format(),
            None
        );
        assert_eq!(
            Header0::from_raw((1 << 8) | Header0::REFERENCE_FREE).format(),
            Some(Format::Bytes)
        );
    }

    #[test]
    fn the_ascii_kind_reads_as_bytes_and_is_told_apart() {
        // ADR-021 E.4 b, the ADR-001 amendment of slice WS-A11.3: kind 33 of FORMAT bits 8–13 —
        // the Bytes kind with the kind's high bit set — is `variableByteAscii`, which every
        // reader of the format sees as `Bytes`.
        assert_eq!(Format::BYTES_ASCII_KIND, 33);
        assert_eq!(Format::from_kind(33), Some(Format::Bytes));
        assert_eq!(
            Format::from_u8(33),
            None,
            "the ASCII kind is no format of its own"
        );
        for format in Format::ALL {
            assert_eq!(Format::from_kind(format as u8), Some(format));
        }
        assert!(
            (6..=63)
                .filter(|&kind| kind != 33)
                .all(|kind| Format::from_kind(kind).is_none())
        );
        // The runtime's decode answers what `format` answers for every assigned kind, whatever
        // the modifiers, and refuses the unassigned kinds 6–31 (5 is the ephemeron's, ADR-023
        // D.1).
        for kind in [0u8, 1, 2, 3, 4, 5, 33] {
            for modifiers in [0, Header0::REFERENCE_FREE, Header0::OVERFLOW_LENGTH] {
                let h = Header0::from_raw((u64::from(kind) << 8) | modifiers | (7 << 40));
                assert_eq!(h.live_format(), h.format(), "kind {kind}");
                assert!(h.format().is_some());
            }
        }
        assert!((6..=31).all(|kind| Header0::from_raw(kind << 8).live_format().is_none()));
        let class = ClassIndex::new(0xABCDEF).unwrap();
        let bytes = Header0::new(class, Format::Bytes, Branch::Value, 0x1234)
            .with_completed(true)
            .with_reference_free(true);
        assert!(!bytes.ascii(), "a fresh byte header is the plain kind");
        let ascii = bytes.with_ascii(true);
        assert!(ascii.ascii());
        assert_eq!((ascii.kind(), bytes.kind()), (33, 1));
        assert_eq!(
            ascii.raw() ^ bytes.raw(),
            1 << 13,
            "only the kind's high bit differs"
        );
        assert_eq!(ascii.format(), Some(Format::Bytes));
        assert_eq!(ascii.live_format(), Some(Format::Bytes));
        assert_eq!(
            (
                ascii.class_index(),
                ascii.size(),
                ascii.branch(),
                ascii.completed(),
                ascii.reference_free()
            ),
            (class, 0x1234, Branch::Value, true, true)
        );
        assert_eq!(ascii.with_ascii(false), bytes);
        assert_eq!(ascii.with_ascii(true), ascii, "idempotent");
        let long = ascii.with_overflow_length();
        assert!(long.ascii() && long.overflow_length() && long.size() == 0);
        assert_eq!(ascii.with_gc_mark(true).without_gc_bits(), ascii);
        assert!(format!("{ascii:?}").contains("ascii") && !format!("{bytes:?}").contains("ascii"));
        assert_eq!(Header0::from_raw(33 << 8).format(), Some(Format::Bytes));
        for format in [
            Format::Pointers,
            Format::Words,
            Format::CompiledCode,
            Format::Weak,
            Format::Ephemeron,
        ] {
            assert!(!Header0::new(class, format, Branch::Value, 1).ascii());
        }
    }

    #[test]
    #[should_panic(expected = "only a byte header takes the ASCII kind")]
    fn only_a_byte_header_takes_the_ascii_kind() {
        let _ = Header0::new(ClassIndex::new(1).unwrap(), Format::Words, Branch::Value, 1)
            .with_ascii(true);
    }

    #[test]
    fn header0_setters_preserve_other_fields() {
        let class = ClassIndex::new(0xABCDEF).unwrap();
        let h = Header0::new(class, Format::Bytes, Branch::Value, 0x123456).with_has_id(true);
        let h2 = h.with_size(7).with_class_index(ClassIndex::new(9).unwrap());
        assert_eq!(
            (
                h2.size(),
                h2.class_index().get(),
                h2.format(),
                h2.branch(),
                h2.has_id()
            ),
            (7, 9, Some(Format::Bytes), Branch::Value, true)
        );
        let h3 = h.with_overflow_length();
        assert_eq!(
            (
                h3.size(),
                h3.overflow_length(),
                h3.class_index(),
                h3.format()
            ),
            (0, true, class, Some(Format::Bytes))
        );
        assert_eq!(h.with_gc_mark(true).without_gc_bits(), h);
    }

    #[test]
    fn forwarding_overlays_the_header() {
        let f = Header0::forwarding(0x7F00_0000_1234_5678);
        assert_eq!(f.forwarding_address(), Some(0x7F00_0000_1234_5678));
        assert!(f.forwarded());
        let plain = Header0::new(
            ClassIndex::new(1).unwrap(),
            Format::Pointers,
            Branch::Identity,
            3,
        );
        assert_eq!(plain.forwarding_address(), None);
        assert!(format!("{f:?}").contains("forwarded"));
        assert!(format!("{plain:?}").contains("class 1"));
    }

    #[test]
    fn header1_fields_round_trip_without_overlap() {
        let h = Header1::new(0xDEAD_BEEF, Tag(0xFFFF_FFFF));
        assert_eq!((h.ident_hash(), h.tag()), (0xDEAD_BEEF, Tag(0xFFFF_FFFF)));
        assert_eq!(Header1::new(0xFFFF_FFFF, Tag::RUNTIME).raw(), 0xFFFF_FFFF);
        assert_eq!(Header1::new(0, Tag(0xFFFF_FFFF)).raw(), 0xFFFF_FFFF << 32);
        assert_eq!(h.with_ident_hash(1).raw(), (0xFFFF_FFFF << 32) | 1);
        assert_eq!(h.with_tag(Tag::VALUE).raw(), (1 << 32) | 0xDEAD_BEEF);
        assert_eq!(Header1::default().raw(), 0);
        assert!(format!("{h:?}").contains("0xdeadbeef"));
    }

    #[test]
    fn tags_follow_adr_002() {
        assert!(Tag::RUNTIME.is_runtime() && !Tag::RUNTIME.is_value());
        assert!(Tag::VALUE.is_value() && !Tag::VALUE.is_runtime());
        assert_eq!((Tag::subdivision(0), Tag::subdivision(1)), (None, None));
        assert_eq!(Tag::subdivision(2), Some(Tag(2)));
        assert_eq!(Tag(2).subdivision_index(), Some(2));
        assert_eq!(
            (
                Tag::RUNTIME.subdivision_index(),
                Tag::VALUE.subdivision_index()
            ),
            (None, None)
        );
        assert_eq!(Tag(u32::MAX).subdivision_index(), Some(u32::MAX));
    }

    #[test]
    #[should_panic(expected = "24-bit field")]
    fn oversized_size_is_rejected() {
        let _ = Header0::new(
            ClassIndex::new(0).unwrap(),
            Format::Pointers,
            Branch::Identity,
            Header0::MAX_SIZE + 1,
        );
    }
}
