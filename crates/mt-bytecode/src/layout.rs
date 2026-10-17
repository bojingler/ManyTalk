//! The heap layout of compiled code, shared by the image builder (`mt-boot`) that writes it
//! and the interpreter (`mt-interp`) that reads it.
//!
//! `mt-heap` scans a `Format::CompiledCode` object exactly like a pointer object: every body
//! slot is an oop. A [`CompiledMethod`](crate::CompiledMethod) therefore becomes one
//! `CompiledCode` object whose leading slots hold the header fields as SmallIntegers or
//! references, followed by the literal frame, with the bytecodes in a separate `Bytes` object
//! referenced from [`method::BYTECODES`]. A [`CompiledBlock`](crate::CompiledBlock) is laid
//! out the same way with its own header slots; a block literal of its enclosing method is a
//! reference to the block's `CompiledCode` object.
//!
//! Lowering is a straight mapping: slot `i` of the heap object is header field `i` for
//! `i < LITERALS_START` and literal `i - LITERALS_START` otherwise, so a literal index in an
//! instruction operand is `slot - LITERALS_START`.
//!
//! The version of this layout and of the instruction set is [`BYTECODE_VERSION`], written into
//! the image header (ADR-005) and compared on load.

/// Version of the instruction set and of the compiled-code layout; bumped on any change to
/// opcode numbering, operand encoding or the slot layouts below.
pub const BYTECODE_VERSION: u64 = 1;

/// Slot layout of a compiled method object.
pub mod method {
    /// `num_args` as a SmallInteger.
    pub const NUM_ARGS: usize = 0;
    /// `num_temps` as a SmallInteger (arguments included).
    pub const NUM_TEMPS: usize = 1;
    /// `max_stack` as a SmallInteger.
    pub const MAX_STACK: usize = 2;
    /// The selector Symbol.
    pub const SELECTOR: usize = 3;
    /// The class (or metaclass) object the method is installed in; the lookup class for
    /// `superSend`.
    pub const CLASS: usize = 4;
    /// The primitive declaration: `nil`, or a `PrimitiveDeclaration` object (name Symbol,
    /// module Symbol or nil, effect-category Symbol, error-variable slot index or nil).
    pub const PRIMITIVE: usize = 5;
    /// The `Bytes` object holding the bytecodes.
    pub const BYTECODES: usize = 6;
    /// Temporary-slot declarations: an Array of `(name Symbol, kind Symbol)` pairs, where the
    /// kind is `#argument`, `#temporary` or `#binding`; the runtime rejects reflective stores
    /// into argument and binding slots (ADR-004).
    pub const TEMPS: usize = 7;
    /// The other pragmas as an Array of `Pragma` objects (or `nil`).
    pub const PRAGMAS: usize = 8;
    /// Source reference: a SmallInteger pair `(start, end)` packed as an Array, or `nil`.
    pub const SOURCE: usize = 9;
    /// First literal slot.
    pub const LITERALS_START: usize = 10;
}

/// Slot layout of a compiled block object.
pub mod block {
    /// `num_args` as a SmallInteger.
    pub const NUM_ARGS: usize = 0;
    /// `num_temps` as a SmallInteger (arguments included).
    pub const NUM_TEMPS: usize = 1;
    /// `max_stack` as a SmallInteger.
    pub const MAX_STACK: usize = 2;
    /// The home method's `CompiledCode` object.
    pub const HOME_METHOD: usize = 3;
    /// `home_depth` as a SmallInteger.
    pub const HOME_DEPTH: usize = 4;
    /// `contains_lexical_nlr` as `true`/`false`.
    pub const CONTAINS_NLR: usize = 5;
    /// The `Bytes` object holding the bytecodes.
    pub const BYTECODES: usize = 6;
    /// Temporary-slot declarations, as for methods.
    pub const TEMPS: usize = 7;
    /// The capture manifest: a `CaptureManifest` object whose entries are `(name Symbol,
    /// kind Symbol `#immutableBinding`/`#mutableCell`/`#self`, scope level, index)` and whose
    /// home descriptor carries class, selector, depth and the non-local-return flag.
    pub const MANIFEST: usize = 8;
    /// Source reference, as for methods.
    pub const SOURCE: usize = 9;
    /// First literal slot.
    pub const LITERALS_START: usize = 10;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_frames_start_after_the_headers() {
        assert_eq!(method::LITERALS_START, method::SOURCE + 1);
        assert_eq!(block::LITERALS_START, block::SOURCE + 1);
        assert_eq!(method::BYTECODES, block::BYTECODES);
        assert_eq!(method::TEMPS, block::TEMPS);
        assert_eq!(BYTECODE_VERSION, 1);
    }
}
