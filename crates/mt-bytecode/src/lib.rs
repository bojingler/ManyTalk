//! Opcode definitions, the heap-independent compiled-code model, the bytecode verifier and
//! a disassembler, shared by the compiler, the image builder and the interpreter.
//!
//! Specification: ADR-005 (bytecode families, verifier duties), ADR-004 (arguments are
//! enforced immutable bindings; binding blocks), ADR-006 hooks 3, 4, 8 and 9 (safepoints at
//! sends and backward jumps; every store is a store instruction routed through the barrier
//! and the store hooks; every primitive carries an effect category), §6.8.3 (capture
//! manifests), §6.8.8 (home descriptors), §6.9.6 (lexical non-local returns).
//!
//! # The instruction set
//!
//! A stack machine with one opcode byte and byte operands, extended by an `ext` prefix for
//! large literal frames and temporary counts (see [`opcode`]):
//!
//! | Family | Instructions |
//! |---|---|
//! | push | `pushReceiverVariable n`, `pushTemporary n`, `pushOuterTemporary level index`, `pushLiteral n`, `pushGlobal n`, `pushSelf`, `pushNil`, `pushTrue`, `pushFalse`, `pushThisContext` |
//! | store | `storeReceiverVariable n`, `storeTemporary n`, `storeOuterTemporary level index`, `storeGlobal n`, the `popStore` forms of the same four, `popBindTemporary n` |
//! | send | `send selector arity`, `superSend selector arity`, `sendSpecial n` (arithmetic and comparison with fallback to an ordinary send) |
//! | control | `jump d`, `jumpIfTrue d`, `jumpIfFalse d`, `jumpBackward d` |
//! | return | `returnMethod`, `returnBlock`, `returnNonLocal` |
//! | closure | `createBlock block copied` |
//! | stack | `pop`, `dup` |
//! | by name | `pushReceiverVariableByName entry` and its two `store` forms: a session's alone, where a changed class layout left no number ([`renumber`](mod@renumber)) |
//!
//! `pushGlobal`/`storeGlobal` read and write global and class-variable bindings held as
//! [`Literal::Global`] and [`Literal::ClassVariable`] literals (they are shared locations
//! under ADR-006 and must go through the barrier, so they are not `pushLiteral`). Every other
//! literal but a block is pushed by `pushLiteral` — since slice WS-B8.1 (ADR-022 J row 3) also
//! [`Literal::CapturePlan`], the completed `CapturePlan` value of a literal `under:` plan, a new
//! kind of literal and no new instruction, so the verifier and [`BYTECODE_VERSION`] 2 are
//! unchanged.
//! `popBindTemporary` initialises an inlined binding-block parameter or loop variable
//! (ADR-004): it is the only instruction that may write a [`TempKind::Binding`] slot, and
//! the compiler emits it once per evaluation of the inlined block. A primitive is a header
//! field of the method with its effect category, not an instruction.
//!
//! **Safepoints**: `send`, `superSend`, `sendSpecial` and `jumpBackward`
//! ([`Instruction::is_safepoint`]). **Stores**: every write to a variable is one of the
//! store instructions above, so the interpreter has exactly one place per location kind to
//! apply the access barrier and the epoch store hook.
//!
//! # Scopes and closures
//!
//! Temporary slots `0..num_args` hold the arguments; declared temporaries and the slots of
//! inlined blocks follow. A block reaches every binding of an enclosing method or block
//! through `pushOuterTemporary level index`, where level 1 is the immediately enclosing
//! scope: the M1b compiler copies nothing into closures (`createBlock ... 0`) and the
//! `copied` operand is reserved for a later flattening optimisation. Each
//! [`CompiledBlock`] carries its [`CaptureManifest`]: every outer binding it or a nested
//! block uses, classified as an immutable binding (arguments, bindings) or a mutable cell
//! (temporaries), plus `self` when the receiver, an instance variable or `super` is used,
//! and the non-authorizing home descriptor.
//!
//! # Heap layout
//!
//! [`layout`] fixes how a method or block becomes a `CompiledCode` heap object (header slots,
//! then the literal frame, bytecodes in a separate `Bytes` object) and the
//! [`BYTECODE_VERSION`] recorded in image headers.
//!
//! # Invariants
//!
//! - [`verify_method`] accepts a method only if every structural property listed in
//!   [`verifier`] holds; the compiler runs it on every result, and the image builder and
//!   the runtime run it before installing code.
//! - [`renumber()`] gives a method the bytecodes that the compiler would give it under the changed
//!   layout of its class, every instruction at its `pc`; where a number cannot say which variable is
//!   meant, the access goes by name, which [`verify_method`] refuses.
//! - Decoding and verification never panic on any byte sequence.
//! - [`disassemble_method`] output is deterministic and used verbatim in golden tests.
//! - [`summary::candidacy`] (ADR-022 B.3; slice M8.0) is a pure function over a method's bytecode
//!   and its blocks' — restricted Level 0's static candidacy summary, advisory only (the runtime
//!   guards decide soundness) and stored nowhere in the image —, which the interpreter's `Level0`
//!   mode computes at the method cache (slice WS-L1.1).

pub mod disassembler;
pub mod layout;
pub mod model;
pub mod opcode;
pub mod renumber;
pub mod summary;
pub mod verifier;

pub use disassembler::{NO_PART_OF_A_NAME, disassemble_code, disassemble_method, is_plain_name};
pub use layout::BYTECODE_VERSION;
pub use model::{
    CaptureEntry, CaptureKind, CaptureManifest, CompiledBlock, CompiledMethod, EffectCategory,
    HomeDescriptor, Literal, PragmaDecl, PrimitiveDecl, SourceSpan, TempDecl, TempKind,
    selector_arity,
};
pub use opcode::{DecodeError, Instruction, Opcode, OperandLayout, SpecialSelector};
pub use renumber::{RenumberError, entries_used, renumber, variables_used};
pub use verifier::{
    VerifyError, VerifyErrorKind, VerifyOptions, verify_method, verify_method_with,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verification_never_panics_on_random_code() {
        let mut state: u64 = 0xD1B5_4A32_D192_ED03;
        for _ in 0..4_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = (state % 24) as usize;
            let bytecodes: Vec<u8> = (0..len)
                .map(|i| {
                    let r = state.rotate_left((i % 61) as u32);
                    let candidates = [
                        0x00u8, 0x01, 0x02, 0x03, 0x05, 0x19, 0x1C, 0x20, 0x22, 0x30, 0x32, 0x33,
                        0x40, 0x41, 0x50, 0x60, 0x61, 0xF0, 0xFF, 1, 2, 3,
                    ];
                    if r.is_multiple_of(3) {
                        candidates[(r % candidates.len() as u64) as usize]
                    } else {
                        (r & 0x7) as u8
                    }
                })
                .collect();
            let method = CompiledMethod {
                selector: "r".into(),
                class_name: "R".into(),
                num_args: 1,
                num_temps: 2,
                max_stack: 3,
                temps: vec![
                    TempDecl::new("a", TempKind::Argument),
                    TempDecl::new("t", TempKind::Temporary),
                ],
                literals: vec![Literal::Symbol("s".into()), Literal::Nil],
                bytecodes,
                primitive: None,
                pragmas: vec![],
                source_span: SourceSpan::default(),
            };
            let _ = verify_method(&method);
            let _ = disassemble_method(&method);
        }
    }
}
