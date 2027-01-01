//! Characters, strings, symbols and bytes (`corpus/PRIMITIVES.md` "Text, symbols, bytes,
//! characters").

use mt_authority::{Access, AccessFault, Denied, Trusted, read_bytes, write_byte_trusted};
use std::borrow::Cow;

use mt_core::Tag;
use mt_heap::AllocRequest;

use crate::local_grants::resolve_again;
use crate::placeholders::string_builder_object as sb;
use crate::runtime::{rt_bytes, rt_set_owned_byte};
use mt_core::Oop;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::runtime::small;
use crate::transactions::{InAttempt, Mode};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// The bytes of `oop` read with the process's authority, copied, or the fault.
fn app_bytes(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Vec<u8>, AccessFault> {
    app_bytes_in(interp, heap, process, oop).map(Cow::into_owned)
}

/// The bytes of `oop` read with the process's authority, borrowed from the heap, or the fault:
/// for the primitives that only look at them (`String >> at:` and `size`), so that a look
/// costs no copy of the whole string. In the process's own mode (ADR-019 C.11): the attempt's
/// when it runs in one, `Plain`'s otherwise — one load of `Process.attempt`. A byte object whose
/// 64-bit units are shared locations — a region-0 object's or a shared region's (D.1, D.7,
/// J.3) — is read unit by unit through the mode into a copy (`mt_authority::read_bytes`,
/// WS-A9.4's audit of bulk reads): `Plain`'s versioned reads, an attempt's view.
fn app_bytes_in<'h>(
    interp: &Interpreter,
    heap: &'h Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Cow<'h, [u8]>, AccessFault> {
    for _ in 0..2 {
        // ADR-022 C.4 (slice WS-L1.1): a speculative attempt's shell reads through the guarded
        // barrier — tag 1 and its own chunks —, never the attempt's TL2 view or `Plain`'s slow
        // path.
        let read = if process.kind.is_shell() {
            read_bytes(
                &mut crate::transactions::Speculative::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                oop,
            )
        } else {
            read_bytes(
                &mut InAttempt::access(&mut process.attempt),
                &interp.authority,
                &mut process.authority,
                heap,
                oop,
            )
        };
        match read {
            Ok(b) => return Ok(b),
            Err(Denied::Retry) => continue,
            Err(Denied::Fault(f)) => return Err(f),
            Err(Denied::Wait(lease)) => return Err(AccessFault::Coordinate(lease)),
            Err(Denied::Turn) => return Err(AccessFault::Turn),
            Err(Denied::HeldBack(mark)) => return Err(AccessFault::HeldBack(mark)),
        }
    }
    Err(AccessFault::Ownership)
}

/// The characters of the UTF-8 `bytes` of a String as [`String::from_utf8_lossy`] reads them
/// (every invalid sequence one U+FFFD), decoded lazily: nothing is copied, and nothing after
/// the last character asked for is looked at.
fn lossy_chars(bytes: &[u8]) -> impl Iterator<Item = char> + '_ {
    bytes.utf8_chunks().flat_map(|chunk| {
        chunk
            .valid()
            .chars()
            .chain((!chunk.invalid().is_empty()).then_some(char::REPLACEMENT_CHARACTER))
    })
}

/// The character at the 0-based character `index` of the UTF-8 `bytes` (as [`lossy_chars`]
/// counts them), `None` past the end, with no position kept. `ascii` says the bytes are those of
/// a value of the ASCII kind (`variableByteAscii`, ADR-021 E.4 b: completion found every byte
/// below 0x80, [`mt_heap::SharedHeap::is_ascii`]): each byte is one character, so the answer is
/// the byte at `index`, in O(1). Otherwise, when every byte up to `index` is ASCII, checked a
/// word at a time, it is the byte at `index`; otherwise the bytes are decoded up to it. That cost
/// is proportional to `index` with a small constant, and nothing is allocated: `String >> at:`
/// used to copy and decode the whole string, so a loop over the characters of a string was
/// quadratic in its length with a large constant (a search through the `Transcript` service's 16
/// KB of recent output took over a second; ADR-017, "Fix notes (WS-K2, M4)"). Since slice WS-K54
/// `String >> at:` reads a completed String that is not of the kind through the worker's
/// [`CharPositions`], so that a loop over its characters is linear; this path is left to a byte
/// object that is not a completed value, whose bytes may still change.
fn char_at(bytes: &[u8], index: usize, ascii: bool) -> Option<char> {
    if ascii {
        return bytes.get(index).map(|&b| char::from(b));
    }
    match bytes.get(..=index) {
        Some(prefix) if prefix.is_ascii() => Some(char::from(prefix[index])),
        _ => lossy_chars(bytes).nth(index),
    }
}

/// The number of characters of the UTF-8 `bytes` (as [`lossy_chars`] counts them), without a
/// copy: the byte count, at once when `ascii` says the bytes are a value's of the ASCII kind
/// (ADR-021 E.4 b; see [`char_at`]), after a check a word at a time when they are otherwise all
/// ASCII.
fn char_count(bytes: &[u8], ascii: bool) -> usize {
    if ascii || bytes.is_ascii() {
        bytes.len()
    } else {
        lossy_chars(bytes).count()
    }
}

/// Whether `byte` is a UTF-8 continuation byte (`0b10xx_xxxx`).
fn is_continuation(byte: u8) -> bool {
    byte & 0xC0 == 0x80
}

/// The character of the unit of the lossy decoding that begins at byte `offset` of `bytes` (a
/// unit boundary below `bytes.len()`), and the unit's length: one valid character, or one invalid
/// sequence read as U+FFFD, as [`lossy_chars`] reads them. A unit is at most four bytes, and the
/// decoder decides it from its own bytes and at most the one after an invalid sequence, so the
/// first unit of the four bytes from `offset` is the unit of the whole — `Utf8Chunks` over the
/// rest of the bytes would validate the whole valid run ahead before answering.
fn unit_at(bytes: &[u8], offset: usize) -> (char, usize) {
    let lead = bytes[offset];
    if lead < 0x80 {
        return (char::from(lead), 1);
    }
    let window = &bytes[offset..bytes.len().min(offset + 4)];
    let chunk = window
        .utf8_chunks()
        .next()
        .expect("a unit boundary below the end");
    match chunk.valid().chars().next() {
        Some(c) => (c, c.len_utf8()),
        None => (char::REPLACEMENT_CHARACTER, chunk.invalid().len()),
    }
}

/// The offset of the unit that ends at the unit boundary `offset` (`0 < offset <= bytes.len()`)
/// in the lossy decoding of `bytes`. A unit takes continuation bytes after its first byte only,
/// so every byte that is not a continuation byte begins one; a unit is at most four bytes, so
/// the unit holding the byte before `offset` begins at the nearest such byte at most three
/// before it — found, the decoding from there reaches `offset` within four bytes —, or at that
/// byte itself when there is none (a stray continuation byte, one U+FFFD), or at the start.
fn unit_before(bytes: &[u8], offset: usize) -> usize {
    let last = offset - 1;
    if bytes[last] < 0x80 {
        return last;
    }
    let floor = offset.saturating_sub(4);
    let mut start = last;
    while start > floor && is_continuation(bytes[start]) {
        start -= 1;
    }
    if start > 0 && is_continuation(bytes[start]) {
        return last;
    }
    let mut at = start;
    loop {
        let next = at + unit_at(bytes, at).1;
        if next >= offset {
            return at;
        }
        at = next;
    }
}

/// The lookups whose String of space 3 a way named, with its byte count, at another recycling
/// count (RV-Y1's case: the position the epoch refused), process-wide.
static STALE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The lookups RV-Y1's case met so far (ADR-037 B.2's `stringAt`; slice WS-Y3): the String a
/// local collection recycled at its address left its way, and the epoch refused it. For the
/// tests.
#[doc(hidden)]
pub fn char_positions_stale() -> u64 {
    STALE.load(std::sync::atomic::Ordering::Relaxed)
}

/// One way of [`CharPositions`]: a character index of a String and the byte offset its
/// character begins at.
#[derive(Clone, Copy)]
struct CharPosition {
    /// The String, compared and never read through; [`Oop::NULL`] in an empty way.
    string: Oop,
    /// Its byte count, compared at every use as well.
    len: usize,
    /// The 0-based character index.
    index: usize,
    /// The offset of the first byte of that character.
    offset: usize,
}

impl CharPosition {
    const EMPTY: CharPosition = CharPosition {
        string: Oop::NULL,
        len: 0,
        index: 0,
        offset: 0,
    };
}

/// A worker's last positions in the characters of Strings that are not of the ASCII kind (slice
/// WS-K54; ADR-021 E.4 b's notes): for each of a few Strings the character `String >> at:` read
/// last and the byte offset it begins at, so that the next `at:` decodes from there — forward, or
/// backward a character at a time — rather than from the first byte. A loop over the characters
/// of such a String, which `ValueSequence >> do:` and every enumeration built on it is, costs
/// O(1) a character instead of O(index), and a search that steps back a little after a partial
/// match, as `String >> indexOfSubstring:` does, costs what it steps; the first `at:` far into a
/// String still decodes from the start, a word at a time over an ASCII stretch.
///
/// Only a **completed** value is looked up here (`string_at`): its bytes never change (§1.3,
/// ADR-015 §5.1), so a position stays true for as long as the oop names the same object, in any
/// process, attempt or mode — the answer is the character the decoding from the start answers,
/// and the receiver is still read under the process's authority first. An oop names another
/// object only after a collection has moved or dropped the first — a discarded attempt's objects
/// included, which the next collection drops (`Heap::discard_attempt`) —, and every collection
/// traces the interpreter, whose trace empties these ways as it empties the method cache. Each
/// way also keeps the String's byte count, compared at every use.
///
/// **Space 3** (ADR-037; slice WS-Y3, the brief's item 9 and RV-Y1's case): under `--low-latency`
/// a local collection recycles lines in place and an ended domain's chunks are pooled, so that a
/// String of space 3 may leave its address to another String with no collection that traces this
/// worker's interpreter — on another worker, the process having moved. The ways keep space 3's
/// recycling count when they were last taken (`mt_heap::SharedHeap::local_recycles_for`), which
/// every recycling advances, and a lookup of a String of space 3 that finds another count forgets
/// every way first: an epoch compared at lookup. The count shares the word of the next way to
/// take, so that the record keeps its size (the interpreter's layout, ADR-037 F.3's off form).
pub(crate) struct CharPositions {
    ways: [CharPosition; CharPositions::WAYS],
    /// The way the next String with none takes, in the two low bits, and space 3's recycling
    /// count the ways were taken at, in the others (0 outside `--low-latency`).
    victim: usize,
    /// The units walked over, forward or backward, in test builds: the order's measure.
    #[cfg(test)]
    walked: u64,
}

impl Default for CharPositions {
    fn default() -> Self {
        CharPositions {
            ways: [CharPosition::EMPTY; CharPositions::WAYS],
            victim: 0,
            #[cfg(test)]
            walked: 0,
        }
    }
}

impl CharPositions {
    /// The Strings followed at once: a loop over one String, a comparison of two, a search of
    /// one in another, with room for a process or two switched in between.
    const WAYS: usize = 4;

    /// The bits of `victim` that name the way; the recycling count above them.
    const WAY_MASK: usize = Self::WAYS - 1;
    const EPOCH_SHIFT: u32 = Self::WAYS.trailing_zeros();

    /// The least index whose walk from the start gives a String a way: a short String's
    /// characters cost little to reach, and the ways stay with the long ones.
    const RECORD_FROM: usize = 32;

    /// Forgets every position at space 3's new recycling count `epoch`, counting RV-Y1's case —
    /// a way that names `string` with its byte count `len`, which the String recycled at its
    /// address would have hit — in [`char_positions_stale`].
    #[cold]
    fn forget(&mut self, string: Oop, len: usize, epoch: usize) {
        if self.ways.iter().any(|w| w.string == string && w.len == len) {
            STALE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        self.ways = [CharPosition::EMPTY; Self::WAYS];
        self.victim = epoch;
    }

    /// Forgets every position: at every collection, which may move or drop the Strings.
    pub(crate) fn clear(&mut self) {
        self.ways = [CharPosition::EMPTY; Self::WAYS];
    }

    /// The character at the 0-based character `index` of the completed value `string`, whose
    /// bytes are `bytes` (as [`lossy_chars`] reads them), `None` past the end: what [`char_at`]
    /// answers, decoded from the nearest of the start and the String's position.
    #[cfg(test)]
    pub(crate) fn char_at(&mut self, string: Oop, bytes: &[u8], index: usize) -> Option<char> {
        self.char_at_in(string, None, bytes, index)
    }

    /// [`char_at`](Self::char_at) for a String whose address space 3's recycling count
    /// `recycles` qualifies (`None` outside space 3).
    pub(crate) fn char_at_in(
        &mut self,
        string: Oop,
        recycles: Option<u64>,
        bytes: &[u8],
        index: usize,
    ) -> Option<char> {
        // A String never has more characters than bytes.
        if index >= bytes.len() {
            return None;
        }
        // Space 3's epoch: another recycling count than the ways' forgets them all.
        if let Some(count) = recycles {
            let epoch = (count as usize) << Self::EPOCH_SHIFT;
            if self.victim & !Self::WAY_MASK != epoch {
                self.forget(string, bytes.len(), epoch);
            }
        }
        let way = self
            .ways
            .iter()
            .position(|w| w.string == string && w.len == bytes.len());
        let (from_index, from_offset) = match way.map(|w| self.ways[w]) {
            Some(p) if index >= p.index || p.index - index < index => (p.index, p.offset),
            _ => (0, 0),
        };
        let (c, offset) = self.walk(bytes, from_index, from_offset, index)?;
        let w = match way {
            Some(w) => w,
            None if index >= Self::RECORD_FROM => {
                let w = self.victim & Self::WAY_MASK;
                self.victim = (self.victim & !Self::WAY_MASK) | ((w + 1) % Self::WAYS);
                w
            }
            None => return Some(c),
        };
        self.ways[w] = CharPosition {
            string,
            len: bytes.len(),
            index,
            offset,
        };
        Some(c)
    }

    /// From the character `from_index`, which begins at byte `from_offset`, to the character
    /// `index`: that character and its offset, `None` past the end.
    fn walk(
        &mut self,
        bytes: &[u8],
        from_index: usize,
        from_offset: usize,
        index: usize,
    ) -> Option<(char, usize)> {
        let mut offset = from_offset;
        if index < from_index {
            for _ in index..from_index {
                offset = unit_before(bytes, offset);
            }
            self.count(from_index - index);
        } else {
            let ahead = index - from_index;
            self.count(ahead);
            // An ASCII stretch is passed a word at a time, each byte a character.
            if let Some(stretch) = bytes.get(offset..=offset.checked_add(ahead)?)
                && stretch.is_ascii()
            {
                return Some((char::from(stretch[ahead]), offset + ahead));
            }
            for _ in 0..ahead {
                if offset >= bytes.len() {
                    return None;
                }
                offset += unit_at(bytes, offset).1;
            }
        }
        (offset < bytes.len()).then(|| (unit_at(bytes, offset).0, offset))
    }

    /// Whether a way holds a position in `string`, in test builds.
    #[cfg(test)]
    fn follows(&self, string: Oop) -> bool {
        self.ways.iter().any(|w| w.string == string)
    }

    #[cfg(test)]
    fn count(&mut self, units: usize) {
        self.walked += units as u64;
    }

    #[cfg(not(test))]
    #[inline(always)]
    fn count(&mut self, _units: usize) {}
}

/// `Character class >> value:`.
pub fn character_from_code_point(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(
        match int_arg(call, process, 0)
            .and_then(|v| u32::try_from(v).ok())
            .and_then(Oop::character)
        {
            Some(c) => PrimResult::Return(c),
            None => PrimResult::Fail,
        },
    )
}

/// `Character >> codePoint`.
pub fn character_code_point(
    _: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    Ok(match call.receiver(process).character_value() {
        Some(c) => PrimResult::Return(small(i64::from(c))),
        None => PrimResult::Fail,
    })
}

/// `Character >> isLetter`, `isUppercase` and `isLowercase` (`characterProperty`): Unicode's
/// derived properties Alphabetic, Uppercase and Lowercase, as Rust's standard library has them —
/// the first is the compiler's letter (`mt_syntax::lexer`). A surrogate has none. Which version of
/// Unicode, [`unicode_version`] tells.
pub fn character_property(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let property: fn(char) -> bool = match rt_bytes(heap, call.selector(interp))? {
        b"isLetter" => char::is_alphabetic,
        b"isUppercase" => char::is_uppercase,
        b"isLowercase" => char::is_lowercase,
        _ => return Ok(PrimResult::Fail),
    };
    Ok(match call.receiver(process).character_value() {
        Some(c) => PrimResult::Return(interp.boolean(char::from_u32(c).is_some_and(property))),
        None => PrimResult::Fail,
    })
}

/// `Character >> asUppercase` and `asLowercase` (`characterCase`): the one character that Unicode's
/// mapping without a language has for the receiver, or the receiver where the mapping has several
/// (`ß`, `İ`) or none: a Character answers a Character.
pub fn character_case(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    fn single(mut mapping: impl Iterator<Item = char>) -> Option<char> {
        mapping.next().filter(|_| mapping.next().is_none())
    }
    let receiver = call.receiver(process);
    let Some(c) = receiver.character_value() else {
        return Ok(PrimResult::Fail);
    };
    let c = char::from_u32(c);
    let mapped = match rt_bytes(heap, call.selector(interp))? {
        b"asUppercase" => c.and_then(|c| single(c.to_uppercase())),
        b"asLowercase" => c.and_then(|c| single(c.to_lowercase())),
        _ => return Ok(PrimResult::Fail),
    };
    Ok(PrimResult::Return(
        mapped
            .and_then(|c| Oop::character(u32::from(c)))
            .unwrap_or(receiver),
    ))
}

/// `String >> asUppercase` and `asLowercase`, a Symbol's too (`stringCase`): a String in Unicode's
/// full mapping without a language, which may be longer (`ß` is `SS`) and has the sigma that ends a
/// word.
pub fn string_case(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let upper = match rt_bytes(heap, call.selector(interp))? {
        b"asUppercase" => true,
        b"asLowercase" => false,
        _ => return Ok(PrimResult::Fail),
    };
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let text = String::from_utf8_lossy(&bytes);
    let mapped = if upper {
        text.to_uppercase()
    } else {
        text.to_lowercase()
    };
    Ok(PrimResult::Return(
        interp.new_string(heap, process, &mapped)?,
    ))
}

/// `RuntimeDiagnostics class >> unicodeVersion` (`unicodeVersion`): the version of Unicode whose
/// properties and case mappings the rows above have, that of the toolchain that built this program.
pub fn unicode_version(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let (major, minor, update) = char::UNICODE_VERSION;
    let version = format!("{major}.{minor}.{update}");
    Ok(PrimResult::Return(
        interp.new_string(heap, process, &version)?,
    ))
}

/// The character at the 0-based character `index` of the byte object `receiver`, whose bytes the
/// process read as `bytes`, `None` past the end — `String >> at:`'s choice of path: the byte at
/// `index` for a value of the ASCII kind (ADR-021 E.4 b); the worker's `positions` for another
/// completed value, whose bytes never change (slice WS-K54); [`char_at`]'s prefix check and
/// decoding for a byte object that is not a completed value, whose bytes may still change.
fn string_char(
    positions: &mut CharPositions,
    heap: &Heap,
    receiver: Oop,
    bytes: &[u8],
    index: usize,
) -> Option<char> {
    if heap.is_ascii(receiver) {
        char_at(bytes, index, true)
    } else if heap.is_completed(receiver) {
        positions.char_at_in(receiver, heap.local_recycles_for(receiver), bytes, index)
    } else {
        char_at(bytes, index, false)
    }
}

/// `String >> at:` (1-based character index into UTF-8; no copy): in O(1) for a value of the
/// ASCII kind (ADR-021 E.4 b; [`char_at`]); for another completed value from the worker's last
/// position in it ([`CharPositions`], slice WS-K54), so that a loop over its characters is
/// linear; for a byte object that is not a completed value the prefix checked a word at a time,
/// then decoded ([`char_at`]). The receiver is read under the process's authority first,
/// whatever its kind.
pub fn string_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(index) = int_arg(call, process, 0) else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    let found = match app_bytes_in(interp, heap, process, receiver) {
        Ok(bytes) if index >= 1 => string_char(
            &mut interp.char_positions,
            heap,
            receiver,
            &bytes,
            index as usize - 1,
        ),
        Ok(_) | Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(match found.and_then(|c| Oop::character(u32::from(c))) {
        Some(c) => PrimResult::Return(c),
        None => PrimResult::Fail,
    })
}

/// `String >> size` (characters; [`char_count`]: no copy, the byte count — at once for a value
/// of the ASCII kind, ADR-021 E.4 b, after a check a word at a time when the bytes are otherwise
/// ASCII).
pub fn string_size(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let count = match app_bytes_in(interp, heap, process, receiver) {
        Ok(bytes) => char_count(&bytes, heap.is_ascii(receiver)),
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(small(count as i64)))
}

/// `RuntimeDiagnostics class >> isAscii: anObject` (§31 diagnostics; ADR-021 E.4 b): whether
/// anObject is a byte value of the ASCII kind (`variableByteAscii`) — a String, Symbol or
/// ByteArray whose bytes completion found all ASCII, so that `String >> at:` and `size` answer
/// it in O(1). `false` for anything else, a value with other bytes or one completed before the
/// kind existed included. An implementation observation for tests and the bootstrap fixpoint
/// (which compares the kinds of the two compilers' literals); equality, hashing and reflection
/// never read the kind.
pub fn value_is_ascii(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let value = call.arg(process, 0);
    Ok(PrimResult::Return(interp.boolean(heap.is_ascii(value))))
}

/// `String >> asSymbol`.
pub fn string_as_symbol(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(interp.intern(heap, process, &bytes)?))
}

/// `Symbol >> asString`.
pub fn symbol_as_string(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::STRING,
        &bytes,
    )?))
}

/// `String >> asByteArray`.
pub fn string_encode_utf8(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::BYTE_ARRAY,
        &bytes,
    )?))
}

/// `ByteArray >> decodeUtf8From:to:` (invalid sequences become U+FFFD).
pub fn bytes_decode_utf8(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (Some(start), Some(stop)) = (int_arg(call, process, 0), int_arg(call, process, 1)) else {
        return Ok(PrimResult::Fail);
    };
    let bytes = match app_bytes(interp, heap, process, call.receiver(process)) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let len = interp
        .logical_len(heap, call.receiver(process))
        .min(bytes.len()) as i64;
    if start < 1 || stop < start - 1 || stop > len || start > len + 1 {
        return Ok(PrimResult::Fail);
    }
    let slice = &bytes[(start - 1) as usize..stop as usize];
    let text = String::from_utf8_lossy(slice).into_owned();
    Ok(PrimResult::Return(interp.new_string(heap, process, &text)?))
}

/// Slot `slot` of the builder `object`, which the caller authorized: a plain load, or — for a
/// builder that is a region-0 or shared region's object — one shared access through the
/// process's mode (ADR-019 J.3, C.11; `rt_shared_slot`). A conflict answers
/// `AccessFault::Conflict`, which `fault` turns into the attempt's retry.
fn builder_slot<M: Mode>(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    object: Oop,
    slot: usize,
) -> Result<Oop, AccessFault> {
    crate::runtime::rt_shared_slot(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        heap,
        object,
        slot,
    )
}

/// What an append finds in its builder.
struct Filled {
    buffer: Oop,
    /// The bytes that the buffer has room for.
    capacity: usize,
    /// Those that are text.
    count: usize,
    /// How many characters it has with those that are to be appended.
    characters: Oop,
}

/// What the slots of a builder hold that is none: its buffer by its identity hash, or the word itself, and the
/// counts that are integers. Two that are alike are of a builder that nobody has changed in between.
#[derive(PartialEq, Eq)]
struct Malformed(u64, Option<i64>, Option<i64>);

/// Reads the slots of `builder`, to which the process was admitted: as plain loads, the attempt's mode's
/// own read of owner-only storage (ADR-019 C.1, C.11), or — a builder that is a region-0 or shared
/// region's object — through the mode, each slot one shared access in `Plain`'s versioned protocol or the
/// attempt's view, its own redo first (J.3; WS-A9.4's audit of `resolve_object`'s callers).
///
/// Everything in the slots is the program's, which can put anything there (`instVarAt:put:`). `Malformed`
/// for a builder that nothing can be appended to: its buffer is no identity object of bytes; a count is no
/// integer, or negative; the bytes are more than the buffer has; or `more` characters do not fit into the
/// count. The two counts need not fit each other: a `reset` beside an append can leave them so.
fn filled<M: Mode>(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    builder: Oop,
    more: i64,
) -> Result<Result<Filled, Malformed>, AccessFault> {
    let mut slot = |slot| builder_slot::<M>(interp, heap, process, builder, slot);
    let mut buffer = slot(sb::PLACEHOLDER_BUFFER)?;
    let (count, chars) = loop {
        let count = slot(sb::PLACEHOLDER_BYTE_COUNT)?.small_integer_value();
        let chars = slot(sb::PLACEHOLDER_CHARACTER_COUNT)?.small_integer_value();
        // A transaction may have been published since the buffer was read. It takes every location
        // before it writes the first (ADR-019 D.5), and a read waits for one that is taken: so where the
        // count is the transaction's, the buffer read now is as well.
        let now = slot(sb::PLACEHOLDER_BUFFER)?;
        if now == buffer {
            break (count, chars);
        }
        buffer = now;
    };
    let malformed = || {
        let named = if buffer.is_reference() {
            u64::from(heap.ident_hash(buffer))
        } else {
            buffer.raw()
        };
        Ok(Err(Malformed(named, count, chars)))
    };
    if !buffer.is_reference()
        || heap.format(buffer) != mt_core::Format::Bytes
        || heap.branch(buffer) != mt_core::Branch::Identity
    {
        return malformed();
    }
    let capacity = interp.logical_len(heap, buffer);
    let characters = chars
        .filter(|&chars| chars >= 0)
        .and_then(|chars| chars.checked_add(more))
        .and_then(Oop::small_integer);
    match (count, characters) {
        (Some(count), Some(characters)) if (0..=capacity as i64).contains(&count) => {
            Ok(Ok(Filled {
                buffer,
                capacity,
                count: count as usize,
                characters,
            }))
        }
        _ => malformed(),
    }
}

/// How an [`append_step`] ends.
enum Appended {
    /// The bytes are in the builder's buffer.
    InPlace,
    /// The builder has the larger buffer, with the text and the bytes.
    Replaced,
    /// Neither has room; nothing is written.
    NoRoom(Filled),
    /// The builder has another buffer than the one that was copied; nothing is written.
    Overtaken,
    /// Nothing can be appended to what the builder holds, and nothing is written.
    Malformed(Malformed),
    /// A mark holds the write back (§16.8.2); nothing is written.
    HeldBack(mt_authority::precedence::Mark),
}

/// Appends `bytes`, `chars` characters, to `builder`: into its buffer where that has room, or else into
/// `grown`, a larger one that nobody else knows, with its room. The builder and its buffer are asked for
/// ([`resolve_again`]: an allocation may lie before this), read once, and everything is decided and written
/// by that.
///
/// **One step for other appends.** Any process that reaches a builder in a shared region, or in region 0,
/// may append to it at any moment, and two that overlapped could leave the buffer of one with the count
/// of the other: a builder that no later append can use. So a lock chosen by the builder's hash lies around
/// the step (`Interpreter::append_to`).
///
/// - *Beneath it* nothing allocates in the heap, reaches a safepoint or makes an exception, and the copy of the
///   text needs no memory of its own. Every index and count is checked, and a refusal is answered, not a panic.
///   What it may wait for is the tables' lock, for a verdict, and one location that a commit or another write
///   has just taken. Neither of those ever waits for this lock. A guard dropped by a panic would open it
///   again, and it is taken whether it is poisoned or not.
/// - *Every append takes it*, and nothing else writes the buffer of a builder in use. `reset` stores its two
///   counts without it. Beside an append one of the two can be lost, but what it leaves is never more bytes
///   than the buffer has. Only `initialize` and reflection put another buffer there; whoever does that to a
///   builder in use can lose what others append, and an append looks at such a builder twice.
/// - *Inside a transaction there is none.* The attempt writes into its own log, its reads are validated, and
///   its commit publishes the buffer and the counts together.
/// - *What stays open:* a transaction that is published just between the last look at the buffer and the store
///   of the larger one. What it has appended is lost, and until the counts are stored, its count stands beside
///   a smaller buffer: another transaction's append and `contents` can signal an error for that.
fn append_step<M: Mode>(
    interp: &Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    builder: Oop,
    grown: Option<(Oop, usize)>,
    (bytes, chars): (&[u8], i64),
) -> Result<Appended, AccessFault> {
    let reached_by_others =
        process.attempt.is_none() && mt_authority::shares(&interp.authority, heap, builder);
    let _step = reached_by_others.then(|| interp.append_to(heap.ident_hash(builder)));
    let _no_stop = heap.no_stop();
    resolve_again(interp, heap, process, builder, Access::Write)?;
    let found = match filled::<M>(interp, heap, process, builder, chars)? {
        Ok(found) => found,
        Err(malformed) => return Ok(Appended::Malformed(malformed)),
    };
    let needed = found.count + bytes.len();
    let larger = match grown {
        _ if needed <= found.capacity => None,
        Some((grown, room)) if needed <= room => Some(grown),
        _ => return Ok(Appended::NoRoom(found)),
    };
    let Some(filled_to) = Oop::small_integer(needed as i64) else {
        return Err(AccessFault::NoSuchSlot);
    };
    let buffer = found.buffer;
    let op = if larger.is_some() {
        Access::Read
    } else {
        Access::Write
    };
    crate::local_grants::resolve_object_of(interp, heap, process, buffer, op)?;
    // §16.8.2 (`crate::progress`): the append writes several units and slots, and a mark may hold it
    // back before the first of them only. A buffer that is replaced is not written.
    const FIRST: usize = sb::PLACEHOLDER_BUFFER;
    const { assert!(FIRST < sb::PLACEHOLDER_BYTE_COUNT && FIRST < sb::PLACEHOLDER_CHARACTER_COUNT) };
    let units = match larger {
        Some(_) => 0..0,
        None => found.count / 8..needed.div_ceil(8),
    };
    let slots = FIRST..sb::PLACEHOLDER_BYTE_COUNT.max(sb::PLACEHOLDER_CHARACTER_COUNT) + 1;
    let _pass = match interp.pass_for(heap, process, [(buffer, units), (builder, slots)]) {
        Ok(pass) => pass,
        Err(mark) => return Ok(Appended::HeldBack(mark)),
    };
    if let Some(grown) = larger {
        // The new buffer is filled before anybody else can see it, an object the attempt allocated
        // inside one (ADR-019 C.11): the trusted store.
        for unit in 0..found.count.div_ceil(8) {
            let mut mode = M::access(&mut process.attempt);
            let t = Trusted::primitive();
            let word = mt_authority::read_unit_trusted(
                &mut mode,
                &interp.authority,
                heap,
                buffer,
                unit,
                t,
            )?;
            let at = unit * 8;
            for (i, b) in (word.to_le_bytes().into_iter().enumerate()).take(found.count - at) {
                write_byte_trusted(heap, grown, at + i, b, Trusted::primitive())?;
            }
        }
        for (i, &b) in bytes.iter().enumerate() {
            write_byte_trusted(heap, grown, found.count + i, b, Trusted::primitive())?;
        }
        #[cfg(debug_assertions)]
        crate::progress::before_an_append_writes(interp, heap, builder, FIRST);
        // A transaction, which takes no lock, may have been published while the text was copied.
        if builder_slot::<M>(interp, heap, process, builder, FIRST)? != buffer {
            return Ok(Appended::Overtaken);
        }
        store::<M>(interp, heap, process, builder, FIRST, grown)?;
    } else {
        append_in_place::<M>(interp, heap, process, &found, bytes)?;
    }
    for (slot, count) in [
        (sb::PLACEHOLDER_BYTE_COUNT, filled_to),
        (sb::PLACEHOLDER_CHARACTER_COUNT, found.characters),
    ] {
        #[cfg(debug_assertions)]
        crate::progress::before_an_append_writes(interp, heap, builder, slot);
        store::<M>(interp, heap, process, builder, slot, count)?;
    }
    Ok(match larger {
        Some(_) => Appended::Replaced,
        None => Appended::InPlace,
    })
}

/// Stores into slot `slot` of `builder` through the barrier, in the mode's form (ADR-037 F.3; slice WS-Y2),
/// its off form testing nothing.
fn store<M: Mode>(
    interp: &Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    builder: Oop,
    slot: usize,
    value: Oop,
) -> Result<(), AccessFault> {
    mt_authority::write_slot_resolving_as::<_, M::Store>(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        &mut process.authority,
        heap,
        builder,
        slot,
        value,
    )
}

/// Writes `bytes` behind the text of the buffer of `found`, which has the room and which the process was
/// admitted to write, through the mode (ADR-019 C.2, C.11): inside an attempt a buffer older than the
/// attempt has each 64-bit unit's old contents undo-logged first, so an abort restores its bytes as
/// well as the builder's counts; the attempt's own buffer is written in place. A buffer that is a shared
/// object — a region-0 or shared region's byte object (J.3) — is written unit by unit through the
/// mode's shared write instead: `Plain`'s versioned writes, an attempt's redo entries, which an abort
/// drops.
fn append_in_place<M: Mode>(
    interp: &Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    found: &Filled,
    bytes: &[u8],
) -> Result<(), AccessFault> {
    let (buffer, count) = (found.buffer, found.count);
    let shared = mt_authority::shares(&interp.authority, heap, buffer);
    let tables = &interp.authority;
    for (i, &b) in bytes.iter().enumerate() {
        let mut mode = M::access(&mut process.attempt);
        let (at, t) = (count + i, Trusted::primitive());
        if shared {
            mt_authority::write_shared_byte_trusted(&mut mode, tables, heap, buffer, at, b, t)?;
        } else {
            rt_set_owned_byte(&mut mode, tables, heap, buffer, at, b)?;
        }
    }
    Ok(())
}

/// How often an append looks at a builder that nothing can be appended to, each time another one. Appends,
/// transactions and `reset` leave none, so only a program that goes on writing nonsense into the slots of a
/// builder comes near it, and the process that appends must not wait for the end of that.
const LOOKS: u32 = 1000;

/// Appends `bytes` (`chars` characters) to the `StringBuilder` receiver. The builder and its
/// buffer are application storage, and both go through the barrier under the process's
/// authority (§4.1, ADR-002). The builder must be writable. The `ByteBuffer` in its slot
/// `buffer` is authorized on its own, because authority over the builder does not extend to
/// what it references (§4.4): a reflective `instVarAt:put:`, or the transfer of the buffer's
/// region, makes the buffer another principal's while the builder stays the process's. An
/// append in place writes the buffer and needs Write. When the buffer is full, it is only read:
/// it is copied into a larger one (same class, the process's allocation domain) that replaces
/// it, so it needs Read. Every check precedes the first effect, so a refused buffer leaves the
/// builder and the buffer untouched (`OwnershipError`). The builder's own slots are stored
/// through the barrier too: a builder in region 0 refuses a process-owned buffer
/// (`BoundaryViolation`, §4.9; ADR-011 E.3), and one in a shared region a buffer that is not admissible for
/// repeated sharing (ADR-019 J.4). `None` when it is done.
///
/// The larger buffer is allocated between two steps ([`append_step`]). Where others have filled the builder
/// beyond it meanwhile, the append begins again, as often as it takes: each time the buffer has at least
/// doubled, since a repeated request is for twice what is needed then. A larger buffer that a step has not
/// used gives its charge back (ADR-018 C.6).
///
/// A builder that nothing can be appended to is looked at once more after a safepoint: what somebody was just
/// changing, slot by slot and without the lock, is no error. The primitive fails into its method for one that
/// is still the same, and for one that somebody changes for the worse again and again ([`LOOKS`]).
fn append_to_builder<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    bytes: &[u8],
    chars: i64,
) -> Result<Option<PrimResult>, VmError> {
    let builder = call.receiver(process);
    // Slice WS-K40: never a closure, whose slots the runtime alone writes
    // (`Interpreter::is_closure`; a method may name the primitive in `BlockClosure`).
    if !builder.is_reference()
        || !heap.format(builder).holds_oops()
        || heap.len(builder) <= sb::PLACEHOLDER_CHARACTER_COUNT
        || interp.is_closure(heap, builder)
    {
        return Ok(Some(PrimResult::Fail));
    }
    if heap.tag(builder) == Tag::VALUE {
        let f = AccessFault::Immutable;
        return Ok(Some(fault(interp, heap, process, call, f)));
    }
    if let Err(f) =
        crate::local_grants::resolve_object_of(interp, heap, process, builder, Access::Write)
    {
        return Ok(Some(fault(interp, heap, process, call, f)));
    }
    let (mut grown, mut again) = (None, false);
    let (mut seen, mut looks) = (None, 0);
    loop {
        let builder = call.receiver(process);
        let step = append_step::<M>(interp, heap, process, builder, grown, (bytes, chars));
        if let Some((unused, _)) = grown.take()
            && !matches!(step, Ok(Appended::Replaced))
        {
            interp.refund_refused(heap, process, unused);
        }
        match step {
            Ok(Appended::InPlace | Appended::Replaced) => return Ok(None),
            Ok(Appended::NoRoom(found)) => {
                let needed = found.count + bytes.len();
                let mut room = (found.capacity * 2).max(needed).max(16);
                if again {
                    room = room.max(needed * 2);
                }
                let class = heap.class_index(found.buffer);
                let tag = interp.alloc_tag(heap, process)?;
                let request = AllocRequest::bytes(class, room).with_tag(tag);
                grown = Some((interp.alloc_as::<M::Store>(heap, process, request)?, room));
                again = true;
            }
            Ok(Appended::Overtaken) => {}
            Ok(Appended::Malformed(now)) => {
                looks += 1;
                if seen.as_ref() == Some(&now) || looks == LOOKS {
                    return Ok(Some(PrimResult::Fail));
                }
                seen = Some(now);
                process.authority.flush();
                let mut roots: [&mut dyn mt_heap::Roots; 2] = [process, interp];
                heap.safepoint(&mut roots);
            }
            Ok(Appended::HeldBack(mark)) => {
                return Ok(Some(interp.park_held_back(process, mark)));
            }
            Err(AccessFault::NoSuchSlot) => return Ok(Some(PrimResult::Fail)),
            // A builder the mode refuses — a region-0 one inside an attempt — is an exception of the
            // attempt, not a fatal error; the bytes written past its count are no contents of it, and
            // an abort restores them.
            Err(f) => return Ok(Some(fault(interp, heap, process, call, f))),
        }
    }
}

/// `StringBuilder >> nextPut: aCharacter`: appends the UTF-8 bytes of the character. In mode `M`
/// (ADR-019 C.5): inside an attempt the builder's buffer and counts are written through the
/// attempt's undo log, so an abort restores a builder older than the attempt — the bytes appended
/// past its restored count are no longer its contents.
pub fn string_builder_next_put<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let character = call.arg(process, 0);
    let Some(code) = character.character_value() else {
        return Ok(PrimResult::Fail);
    };
    // A surrogate is a code point and so a Character (§1.11), and UTF-8 has no form for it: a text
    // holds U+FFFD in its place, as it does for bytes that are no UTF-8 (`bytes_decode_utf8`).
    let c = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
    let mut buf = [0u8; 4];
    let encoded = c.encode_utf8(&mut buf);
    if let Some(r) = append_to_builder::<M>(interp, heap, process, call, encoded.as_bytes(), 1)? {
        return Ok(r);
    }
    Ok(PrimResult::Return(character))
}

/// `StringBuilder >> nextPutAll: aString` (a String or Symbol), in mode `M` (see
/// [`string_builder_next_put`]).
pub fn string_builder_next_put_all<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let text = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, text, well_known_classes::STRING)
        && !interp.is_instance_of_well_known(heap, text, well_known_classes::SYMBOL)
    {
        return Ok(PrimResult::Fail);
    }
    let bytes = match app_bytes(interp, heap, process, text) {
        Ok(b) => b,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let chars = char_count(&bytes, heap.is_ascii(text)) as i64;
    if let Some(r) = append_to_builder::<M>(interp, heap, process, call, &bytes, chars)? {
        return Ok(r);
    }
    Ok(PrimResult::Return(call.arg(process, 0)))
}

/// `ByteBuffer >> byteArrayFrom:to:`: a completed ByteArray copy of bytes `start..stop`.
pub fn byte_buffer_as_byte_array(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (Some(start), Some(stop)) = (int_arg(call, process, 0), int_arg(call, process, 1)) else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    let bytes = match app_bytes(interp, heap, process, receiver) {
        Ok(b) => b,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let len = interp.logical_len(heap, receiver).min(bytes.len()) as i64;
    if start < 1 || stop < start - 1 || stop > len || start > len + 1 {
        return Ok(PrimResult::Fail);
    }
    let slice = bytes[(start - 1) as usize..stop as usize].to_vec();
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::BYTE_ARRAY,
        &slice,
    )?))
}

#[cfg(test)]
mod tests {
    use super::{
        CharPositions, char_at, char_count, lossy_chars, string_char, unit_at, unit_before,
    };
    use crate::Interpreter;
    use mt_core::{Branch, ClassIndex, Oop, WorkerId};
    use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet};

    /// Byte strings covering ASCII, multi-byte characters before, after and around an index,
    /// and invalid sequences (each one U+FFFD under `from_utf8_lossy`).
    fn samples() -> Vec<Vec<u8>> {
        let mut long = b"keptmissed".repeat(1638);
        long.extend_from_slice("a marker \u{2192} for contents".as_bytes());
        vec![
            Vec::new(),
            b"a".to_vec(),
            b"one two\r3".to_vec(),
            "h\u{e9}llo w\u{f6}rld".as_bytes().to_vec(),
            "\u{2192} at the start".as_bytes().to_vec(),
            "ends with \u{fc}".as_bytes().to_vec(),
            "\u{1d11e} and \u{65e5}\u{672c}".as_bytes().to_vec(),
            vec![b'a', 0xFF, b'b', 0xC3, b'c', 0xE2, 0x86, b'd', 0x80, 0x80],
            vec![0xF0, 0x9D, 0x84],
            long,
        ]
    }

    #[test]
    fn characters_are_read_as_from_utf8_lossy_reads_them() {
        for bytes in samples() {
            let expected: Vec<char> = String::from_utf8_lossy(&bytes).chars().collect();
            assert_eq!(
                lossy_chars(&bytes).collect::<Vec<_>>(),
                expected,
                "{bytes:?}"
            );
            assert_eq!(char_count(&bytes, false), expected.len(), "{bytes:?}");
            for (i, c) in expected.iter().enumerate() {
                assert_eq!(char_at(&bytes, i, false), Some(*c), "{bytes:?} at {i}");
            }
            assert_eq!(char_at(&bytes, expected.len(), false), None, "{bytes:?}");
            assert_eq!(char_at(&bytes, usize::MAX, false), None, "{bytes:?}");
        }
    }

    #[test]
    fn ascii_characters_are_read_without_decoding_the_rest() {
        // The bytes after an ASCII index are not looked at: invalid UTF-8 there does not change
        // what `at:` answers before it, and the count of an ASCII string is its length.
        let mut bytes = b"abc".repeat(10_000);
        assert_eq!(char_count(&bytes, false), 30_000);
        bytes.push(0xFF);
        assert_eq!(char_at(&bytes, 29_999, false), Some('c'));
        assert_eq!(
            char_at(&bytes, 30_000, false),
            Some(char::REPLACEMENT_CHARACTER)
        );
        assert_eq!(char_count(&bytes, false), 30_001);
    }

    #[test]
    fn a_value_of_the_ascii_kind_answers_what_the_decoding_answers() {
        // ADR-021 E.4 b: the kind's O(1) path and the word-at-a-time path agree on every byte
        // string the kind is set on — completion sets it only when every byte is below 0x80.
        let mut long = b"keptmissed".repeat(1638);
        long.extend_from_slice(b"\x00\x7F end");
        for bytes in [Vec::new(), b"a".to_vec(), b"one two\r3".to_vec(), long] {
            assert!(bytes.is_ascii());
            assert_eq!(char_count(&bytes, true), char_count(&bytes, false));
            for i in 0..bytes.len() {
                assert_eq!(
                    char_at(&bytes, i, true),
                    char_at(&bytes, i, false),
                    "at {i}"
                );
            }
            assert_eq!(char_at(&bytes, bytes.len(), true), None);
            assert_eq!(char_at(&bytes, usize::MAX, true), None);
        }
    }

    /// Byte strings of every kind of unit — ASCII, two-, three- and four-byte characters, and
    /// invalid sequences: stray continuation bytes, truncated sequences, overlong and surrogate
    /// leads, bytes no sequence holds —, drawn from a fixed xorshift, the same at every run.
    fn mixed(seed: u64, count: usize) -> Vec<Vec<u8>> {
        const UNITS: [&[u8]; 16] = [
            b"a",
            b"\n",
            "\u{e4}".as_bytes(),
            "\u{2192}".as_bytes(),
            "\u{1d11e}".as_bytes(),
            &[0x80],
            &[0xBF, 0x80],
            &[0xC3],
            &[0xE2, 0x86],
            &[0xF0, 0x9D, 0x84],
            &[0xC0, 0xAF],
            &[0xE0, 0x80, 0x80],
            &[0xED, 0xA0, 0x80],
            &[0xF4, 0x90, 0x80, 0x80],
            &[0xFF],
            &[0xF8, 0x88, 0x80, 0x80, 0x80],
        ];
        let mut state = seed | 1;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        (0..count)
            .map(|_| {
                let units = (next() % 40) as usize;
                (0..units)
                    .flat_map(|_| {
                        UNITS[(next() % UNITS.len() as u64) as usize]
                            .iter()
                            .copied()
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn units_forward_and_backward_follow_the_lossy_decoding() {
        // Slice WS-K54: `unit_at` from each boundary reads the characters `from_utf8_lossy` reads,
        // and `unit_before` finds every boundary again from the next one, over byte strings that
        // hold every kind of invalid sequence next to every kind of character.
        let mut all = samples();
        all.extend(mixed(0x5eed, 2_000));
        for bytes in all {
            let expected: Vec<char> = String::from_utf8_lossy(&bytes).chars().collect();
            let mut boundaries = vec![0];
            let mut read = Vec::new();
            while let Some(&at) = boundaries.last().filter(|&&at| at < bytes.len()) {
                let (c, len) = unit_at(&bytes, at);
                read.push(c);
                boundaries.push(at + len);
            }
            assert_eq!(read, expected, "{bytes:?}");
            assert_eq!(boundaries.last(), Some(&bytes.len()), "{bytes:?}");
            for pair in boundaries.windows(2) {
                assert_eq!(
                    unit_before(&bytes, pair[1]),
                    pair[0],
                    "{bytes:?} before {}",
                    pair[1]
                );
            }
        }
    }

    #[test]
    fn positions_answer_what_the_decoding_answers_in_every_order() {
        // Slice WS-K54: through the positions, forward, backward, by strides and two Strings in
        // turn, every character is the one the decoding from the start answers — U+FFFD for each
        // invalid sequence —, and an index past the end answers `None`.
        let mut all = samples();
        all.extend(mixed(0xc0ffee, 300));
        let mut positions = CharPositions::default();
        for (k, bytes) in all.iter().enumerate() {
            let string = Oop::from_address(0x10_0000 + 64 * k as u64);
            let expected: Vec<char> = String::from_utf8_lossy(bytes).chars().collect();
            let n = expected.len();
            let mut order: Vec<usize> = (0..n).chain((0..n).rev()).collect();
            order.extend((0..n).step_by(7).chain((0..n).rev().step_by(3)));
            order.extend([n, n + 1, bytes.len(), usize::MAX, 0]);
            for &i in &order {
                assert_eq!(
                    positions.char_at(string, bytes, i),
                    expected.get(i).copied(),
                    "{bytes:?} at {i}"
                );
            }
            // Two Strings in turn, as a comparison reads them.
            let other = &all[(k + 1) % all.len()];
            let other_string = Oop::from_address(0x20_0000 + 64 * k as u64);
            let other_expected: Vec<char> = String::from_utf8_lossy(other).chars().collect();
            for i in 0..n.max(other_expected.len()) {
                assert_eq!(
                    positions.char_at(string, bytes, i),
                    expected.get(i).copied()
                );
                assert_eq!(
                    positions.char_at(other_string, other, i),
                    other_expected.get(i).copied()
                );
            }
        }
    }

    #[test]
    fn a_position_is_used_only_for_its_own_string_and_length() {
        // Slice WS-K54: a way is the oop's and the byte count's; another String at the same oop
        // with another count is decoded from the start, and after `clear` (every collection) a
        // String of the same count at the same oop is too.
        let string = Oop::from_address(0x30_0000);
        let first = "\u{e4}".repeat(100);
        let longer = format!("a{}", "\u{2192}".repeat(100));
        let mut positions = CharPositions::default();
        assert_eq!(
            positions.char_at(string, first.as_bytes(), 60),
            Some('\u{e4}')
        );
        assert_eq!(
            positions.char_at(string, longer.as_bytes(), 61),
            Some('\u{2192}')
        );
        assert_eq!(positions.char_at(string, longer.as_bytes(), 0), Some('a'));
        positions.clear();
        let same_count = format!("{}{}", "b".repeat(100), "\u{fc}".repeat(50));
        assert_eq!(same_count.len(), first.len());
        assert_eq!(
            positions.char_at(string, same_count.as_bytes(), 60),
            Some('b')
        );
        assert_eq!(
            positions.char_at(string, same_count.as_bytes(), 120),
            Some('\u{fc}')
        );
    }

    #[test]
    fn a_string_recycled_at_its_address_in_space_3_is_decoded_afresh() {
        // RV-Y1's case (ADR-037 B.2's `stringAt`; slice WS-Y3): s1, 'é' and 60 $a, leaves its
        // address to s2, 20 'é' and 22 $b, of the same 62 bytes, by a local collection that
        // empties no worker's positions; space 3's recycling count, compared at lookup, refuses
        // s1's position, so `s2 at: 30` answers $b where s1's position would answer garbage.
        let string = Oop::from_address(0x30_0000);
        let s1 = format!("\u{e9}{}", "a".repeat(60));
        let s2 = format!("{}{}", "\u{e9}".repeat(20), "b".repeat(22));
        assert_eq!(s1.len(), s2.len());
        let mut positions = CharPositions::default();
        assert_eq!(
            positions.char_at_in(string, Some(7), s1.as_bytes(), 50),
            Some('a')
        );
        let stale = super::char_positions_stale();
        assert_eq!(
            positions.char_at_in(string, Some(8), s2.as_bytes(), 30),
            Some('b')
        );
        assert!(
            super::char_positions_stale() > stale,
            "the epoch refused s1's way"
        );
        // A String outside space 3 compares no count; the epoch stays.
        assert_eq!(
            positions.char_at_in(string, Some(8), s2.as_bytes(), 35),
            Some('b')
        );
        assert_eq!(
            positions.char_at_in(string, Some(8), s2.as_bytes(), 10),
            Some('\u{e9}')
        );
    }

    #[test]
    fn a_scan_through_positions_is_linear_by_the_units_walked() {
        // Slice WS-K54, the order by counts: over a String of 16 384 characters with a two-byte
        // character first — never of the ASCII kind —, a forward scan walks one unit a character,
        // a backward scan as much after its first index, and a search that steps back after
        // each partial match what it steps; from the start every `at:` would walk its index, about
        // n * n / 2 units for the scan.
        let n = 16_384;
        let text: String = std::iter::once('\u{e4}')
            .chain((1..n).map(|i| match i % 5 {
                0 => '\u{2192}',
                1 => '\u{1d11e}',
                _ => char::from(b'a' + (i % 26) as u8),
            }))
            .collect();
        let bytes = text.as_bytes();
        let expected: Vec<char> = text.chars().collect();
        let string = Oop::from_address(0x40_0000);
        let mut positions = CharPositions::default();
        for (i, &c) in expected.iter().enumerate() {
            assert_eq!(positions.char_at(string, bytes, i), Some(c));
        }
        // The first `RECORD_FROM` indices walk from the start, a constant.
        let head = (CharPositions::RECORD_FROM * CharPositions::RECORD_FROM) as u64;
        let forward = positions.walked;
        assert!(
            forward <= n as u64 + head,
            "forward: one unit a character, {forward}"
        );
        positions.walked = 0;
        positions.clear();
        for i in (0..n).rev() {
            assert_eq!(positions.char_at(string, bytes, i), Some(expected[i]));
        }
        let backward = positions.walked;
        assert!(
            backward <= 2 * n as u64,
            "backward: the first index, then one, {backward}"
        );
        positions.walked = 0;
        for start in 0..n - 4 {
            for offset in 0..4 {
                assert_eq!(
                    positions.char_at(string, bytes, start + offset),
                    Some(expected[start + offset])
                );
            }
        }
        assert!(
            positions.walked <= 6 * n as u64,
            "a search: {}",
            positions.walked
        );
        assert!((n * n / 2) as u64 > 1_000 * (forward + backward));
    }

    /// A heap of its own for the tests that need real objects.
    fn small_heap() -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        })
    }

    #[test]
    fn string_at_reads_only_a_completed_string_not_of_the_kind_through_the_positions() {
        // Slice WS-K54: `String >> at:`'s choice of path. A completed String with characters
        // beyond ASCII is read through the positions, which then follow it; a completed ASCII
        // String has the kind and a byte object not completed keeps the prefix check and the
        // decoding, neither taking a way; all three answer the decoding's characters.
        let mut heap = small_heap();
        let mut roots = RootSet::new();
        let class = ClassIndex::new(1).unwrap();
        let plain = "\u{e4}\u{2192}".repeat(30);
        let ascii = "ab".repeat(30);
        for (bytes, complete) in [
            (plain.as_bytes(), true),
            (ascii.as_bytes(), true),
            (plain.as_bytes(), false),
        ] {
            let request = AllocRequest::bytes(class, bytes.len()).in_branch(Branch::Value);
            let oop = heap.alloc(WorkerId(0), &mut roots, request).unwrap();
            heap.set_bytes(oop, bytes);
            if complete {
                heap.complete_value(oop, 7).unwrap();
            }
            roots.oops.push(oop);
        }
        let [completed, kind, construction] = roots.oops[..] else {
            panic!("three objects");
        };
        assert!(!heap.is_ascii(completed) && heap.is_ascii(kind));
        assert!(!heap.is_completed(construction));
        let mut positions = CharPositions::default();
        for (oop, text, followed) in [
            (completed, &plain, true),
            (kind, &ascii, false),
            (construction, &plain, false),
        ] {
            let bytes = text.as_bytes();
            for (i, c) in text.chars().enumerate() {
                assert_eq!(string_char(&mut positions, &heap, oop, bytes, i), Some(c));
            }
            assert_eq!(
                string_char(&mut positions, &heap, oop, bytes, bytes.len()),
                None
            );
            assert_eq!(positions.follows(oop), followed, "{text:?}");
        }
    }

    #[test]
    fn a_collection_empties_the_positions() {
        // Slice WS-K54: every collection traces the interpreter, whose trace forgets the
        // positions with the method cache — an oop may name another object afterwards.
        let mut heap = small_heap();
        let mut interp = Interpreter::new(&heap);
        let text = "\u{e4}".repeat(100);
        let string = Oop::from_address(0x50_0000);
        assert_eq!(
            interp.char_positions.char_at(string, text.as_bytes(), 40),
            Some('\u{e4}')
        );
        assert!(interp.char_positions.follows(string));
        heap.collect(&mut [&mut interp]);
        assert!(!interp.char_positions.follows(string));
    }
}
