//! The static candidacy summary of restricted Level 0 (ADR-022 B.1, B.3; §30.1–30.2; slice
//! M8.0): a pure function over a method's bytecode and its blocks' that says whether a send of
//! the method is worth *trying* as a speculative attempt. It decides candidacy only (C.1);
//! soundness never rests on it — the `Speculative` mode's runtime guards do (B.1, C.4) — and
//! §30.2's safe choice for what it cannot see (the callees of dynamic dispatch, the receiver's
//! mutability) is the guard. Callees are not analysed.
//!
//! The summary is stored nowhere in the image (`Kernel-Compiler` mirrors nothing, the fixpoint is
//! untouched; ADR-005's amendment). **As built (slice WS-L1.1; open question 14):** the
//! interpreter's `Level0` mode computes it on the first `Send` that reaches a method-cache entry
//! on a worker, keeps the nine bits in the worker's predictor record of the method (which
//! survives a collection) and packs B.1's `summary` byte beside the entry with the decision they
//! make — classified, a candidate (`may_speculate` and a cost hint), `NO_RECEIVER_READ` — so
//! that a send of a method that may never speculate costs one bit test (C.1).
//!
//! The bits ([`Candidacy`]): `NO_MANAGED_STORE` (no `storeReceiverVariable` 0x10,
//! `popStoreReceiverVariable` 0x18, `storeOuterTemporary` 0x12, `popStoreOuterTemporary` 0x1A,
//! `storeGlobal` 0x13 or `popStoreGlobal` 0x1B in the method or any of its blocks; the temporary
//! stores 0x11, 0x19 and 0x1C are the attempt's own frames'), `NO_THIS_CONTEXT` (no
//! `pushThisContext` 0x09), `NO_RECEIVER_READ` (no `pushReceiverVariable` 0x00,
//! `storeReceiverVariable` or `popStoreReceiverVariable`, and since slice WS-L1.6 no `pushSelf`
//! 0x05 but one that a `returnMethod` 0x40 follows directly: the method's own code neither touches
//! the receiver's slots nor hands the receiver on — a send to `self`, `self` passed on, `self` a
//! block answers or returns non-locally —, which admits an ordinary receiver, C.1; the method's own
//! `^ self` reads nothing of it), `PRIMITIVE_OK` (the method's own `<primitive:>` is `Pure`,
//! `ImmutableRead`, `ManagedReadWrite` or absent, and not `objectId`, §2.5), `HAS_LOOP` (a
//! `jumpBackward` 0x33 anywhere: the cost hint) and `sends` (the `send` and `superSend` count,
//! saturating at 15: the other hint; `sendSpecial` is arithmetic and comparison, never a
//! candidate). [`Candidacy::may_speculate`] is `NO_MANAGED_STORE && NO_THIS_CONTEXT &&
//! PRIMITIVE_OK`; the predictor (H.2) refines it with the hints and the site's history. Code that
//! does not decode — which verified code never is — answers the conservative summary: nothing may
//! speculate.

use crate::model::{CompiledMethod, EffectCategory};
use crate::opcode::Instruction;

/// The static candidacy summary of one method (ADR-022 B.3): five bits and a four-bit send count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Candidacy {
    bits: u16,
}

impl Candidacy {
    /// No managed store in the method or its blocks: no store into a receiver variable, an
    /// outer temporary or a binding (the stores E.1's row 10 makes barriers).
    pub const NO_MANAGED_STORE: u16 = 1 << 0;
    /// No `pushThisContext` (E.1's row 8; ADR-009 P8).
    pub const NO_THIS_CONTEXT: u16 = 1 << 1;
    /// No read or store of a receiver variable and, since slice WS-L1.6, no push of `self` but
    /// one a `returnMethod` follows directly (the method's own `^ self`): the method's own code
    /// neither touches `self`'s slots nor hands `self` on, so an ordinary receiver is admitted
    /// (C.1; open question 16; D51).
    pub const NO_RECEIVER_READ: u16 = 1 << 2;
    /// The method's own primitive, if any, is `Pure`, `ImmutableRead` or `ManagedReadWrite` and
    /// not `objectId` (§2.5: observing an ID reserves it).
    pub const PRIMITIVE_OK: u16 = 1 << 3;
    /// A backward jump somewhere in the method or its blocks: the cost hint of H.2.
    pub const HAS_LOOP: u16 = 1 << 4;
    /// The bit position of the send count.
    const SENDS_SHIFT: u32 = 8;
    /// The send count saturates here (four bits).
    pub const SENDS_MAX: u8 = 15;
    /// The summary of code that does not decode, or that no analysis has seen: nothing may
    /// speculate, no hint.
    pub const NONE: Candidacy = Candidacy { bits: 0 };

    /// A summary from its bits (the inverse of [`Candidacy::bits`]).
    pub const fn from_bits(bits: u16) -> Candidacy {
        Candidacy { bits }
    }

    /// The bits, the flags in the low byte and the send count above them.
    pub const fn bits(self) -> u16 {
        self.bits
    }

    /// Whether `flag` — one of the five flag constants — is set.
    pub const fn has(self, flag: u16) -> bool {
        self.bits & flag == flag
    }

    /// The `send`/`superSend` count, saturating at [`Candidacy::SENDS_MAX`].
    pub const fn sends(self) -> u8 {
        ((self.bits >> Self::SENDS_SHIFT) & 0xF) as u8
    }

    /// B.3's `MAY_SPECULATE`: the method's own code shows no barrier a static summary can see.
    pub const fn may_speculate(self) -> bool {
        self.has(Self::NO_MANAGED_STORE | Self::NO_THIS_CONTEXT | Self::PRIMITIVE_OK)
    }

    const fn with_sends(self, sends: u8) -> Candidacy {
        let sends = if sends > Self::SENDS_MAX {
            Self::SENDS_MAX
        } else {
            sends
        };
        Candidacy {
            bits: (self.bits & 0xFF) | ((sends as u16) << Self::SENDS_SHIFT),
        }
    }
}

/// The static candidacy summary of `method` (ADR-022 B.3): a pure function over its bytecodes and
/// its blocks', depth first; see the module documentation for the bits.
pub fn candidacy(method: &CompiledMethod) -> Candidacy {
    let codes = std::iter::once(method.bytecodes.as_slice())
        .chain(method.blocks().into_iter().map(|b| b.bytecodes.as_slice()));
    let primitive = method
        .primitive
        .as_ref()
        .map(|decl| (decl.name.as_str(), decl.effect));
    candidacy_of(codes, primitive)
}

/// [`candidacy`] over the bytecode sequences of a method and of all its blocks, nested ones
/// included, in any order, and the method's own primitive — its name and effect category, or
/// `None` without one (slice WS-L1.1): the form the runtime computes at the method cache from a
/// method object of the heap (B.1), the same function as the model's, so the two never differ.
pub fn candidacy_of<'a>(
    codes: impl IntoIterator<Item = &'a [u8]>,
    primitive: Option<(&str, EffectCategory)>,
) -> Candidacy {
    let mut no_managed_store = true;
    let mut no_this_context = true;
    let mut no_receiver_read = true;
    let mut has_loop = false;
    let mut sends: u8 = 0;
    for code in codes {
        let Ok(decoded) = Instruction::decode_all(code) else {
            return Candidacy::NONE;
        };
        for (k, &(_, instruction)) in decoded.iter().enumerate() {
            match instruction {
                // §28.3 (slice WS-LY2): an access by name may signal that the variable is gone.
                instruction if instruction.by_name().is_some() => return Candidacy::NONE,
                Instruction::StoreReceiverVariable(_)
                | Instruction::PopStoreReceiverVariable(_) => {
                    no_managed_store = false;
                    no_receiver_read = false;
                }
                Instruction::StoreOuterTemporary { .. }
                | Instruction::PopStoreOuterTemporary { .. }
                | Instruction::StoreGlobal(_)
                | Instruction::PopStoreGlobal(_) => no_managed_store = false,
                Instruction::PushReceiverVariable(_) => no_receiver_read = false,
                // Slice WS-L1.6 (D51; C9.1's row 5): a push of `self` hands the receiver on —
                // its own sends to `self`, `self` passed on as an argument, `self` a block answers
                // or returns non-locally (`returnNonLocal`) —, which reads it as surely as a slot
                // read. The method's own return of the receiver, `pushSelf` followed directly by
                // `returnMethod` (`^ self`, the implicit return of every method that ends without
                // one, an inlined branch's), reads nothing of it: the slice measured counting it
                // too and kept this leaner rule (ADR-022's notes of slice L1.6).
                Instruction::PushSelf => {
                    let returned =
                        matches!(decoded.get(k + 1), Some((_, Instruction::ReturnMethod)));
                    if !returned {
                        no_receiver_read = false;
                    }
                }
                Instruction::PushThisContext => no_this_context = false,
                Instruction::JumpBackward(_) => has_loop = true,
                Instruction::Send { .. } | Instruction::SuperSend { .. } => {
                    sends = sends.saturating_add(1);
                }
                _ => {}
            }
        }
    }
    let primitive_ok = match primitive {
        None => true,
        Some((name, effect)) => {
            name != "objectId"
                && matches!(
                    effect,
                    EffectCategory::Pure
                        | EffectCategory::ImmutableRead
                        | EffectCategory::ManagedReadWrite
                )
        }
    };
    let mut bits = 0u16;
    for (set, flag) in [
        (no_managed_store, Candidacy::NO_MANAGED_STORE),
        (no_this_context, Candidacy::NO_THIS_CONTEXT),
        (no_receiver_read, Candidacy::NO_RECEIVER_READ),
        (primitive_ok, Candidacy::PRIMITIVE_OK),
        (has_loop, Candidacy::HAS_LOOP),
    ] {
        if set {
            bits |= flag;
        }
    }
    Candidacy::from_bits(bits).with_sends(sends)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CaptureManifest, CompiledBlock, Literal, PrimitiveDecl, SourceSpan};
    use crate::opcode::Instruction as I;
    use crate::opcode::SpecialSelector;

    fn code(instructions: &[I]) -> Vec<u8> {
        let mut out = Vec::new();
        for i in instructions {
            i.encode(&mut out);
        }
        out
    }

    fn block(instructions: &[I], literals: Vec<Literal>) -> Literal {
        Literal::Block(Box::new(CompiledBlock {
            num_args: 0,
            num_temps: 0,
            max_stack: 2,
            temps: vec![],
            literals,
            bytecodes: code(instructions),
            manifest: CaptureManifest::default(),
            contains_lexical_nlr: false,
            home_depth: 1,
            source_span: SourceSpan::new(0, 0),
        }))
    }

    fn method(instructions: &[I], literals: Vec<Literal>) -> CompiledMethod {
        CompiledMethod {
            selector: "probe".into(),
            class_name: "Probe".into(),
            num_args: 0,
            num_temps: 1,
            max_stack: 4,
            temps: vec![],
            literals,
            bytecodes: code(instructions),
            primitive: None,
            pragmas: vec![],
            source_span: SourceSpan::default(),
        }
    }

    fn with_primitive(mut m: CompiledMethod, name: &str, effect: EffectCategory) -> CompiledMethod {
        m.primitive = Some(PrimitiveDecl {
            name: name.into(),
            module: None,
            effect,
            error_variable: None,
        });
        m
    }

    const ALL_CLEAN: u16 = Candidacy::NO_MANAGED_STORE
        | Candidacy::NO_THIS_CONTEXT
        | Candidacy::NO_RECEIVER_READ
        | Candidacy::PRIMITIVE_OK;

    #[test]
    fn a_pure_straight_line_method_may_speculate_with_its_send_count() {
        // `^ (self f: 1) + (self g: 2)`: two sends, no loop; since slice WS-L1.6 the sends to
        // `self` read the receiver, so only a receiver of tag 1, a class or an immediate is
        // admitted.
        let m = method(
            &[
                I::PushSelf,
                I::PushLiteral(0),
                I::Send {
                    selector: 1,
                    arity: 1,
                },
                I::PushSelf,
                I::PushLiteral(2),
                I::Send {
                    selector: 3,
                    arity: 1,
                },
                I::SendSpecial(SpecialSelector::Plus),
                I::ReturnMethod,
            ],
            vec![],
        );
        let c = candidacy(&m);
        assert_eq!(
            c.bits(),
            (ALL_CLEAN & !Candidacy::NO_RECEIVER_READ) | (2 << 8)
        );
        assert!(c.may_speculate());
        assert_eq!(c.sends(), 2, "sendSpecial is not counted");
        assert!(!c.has(Candidacy::HAS_LOOP));
        assert_eq!(Candidacy::from_bits(c.bits()), c);
    }

    #[test]
    fn the_temporary_stores_are_the_attempts_own_and_a_loop_is_the_hint() {
        // `| x | x := 0. [ x < 10 ] whileTrue: [ x := x + 1 ]. ^ x`, as the compiler inlines it.
        let m = method(
            &[
                I::PushLiteral(0),
                I::PopStoreTemporary(0),
                I::PushTemporary(0),
                I::PushLiteral(1),
                I::SendSpecial(SpecialSelector::Less),
                I::JumpIfFalse(9),
                I::PushTemporary(0),
                I::PushLiteral(2),
                I::SendSpecial(SpecialSelector::Plus),
                I::PopStoreTemporary(0),
                I::JumpBackward(14),
                I::PushTemporary(0),
                I::PopBindTemporary(0),
                I::StoreTemporary(0),
                I::ReturnMethod,
            ],
            vec![],
        );
        let c = candidacy(&m);
        assert_eq!(c.bits(), ALL_CLEAN | Candidacy::HAS_LOOP);
        assert!(c.may_speculate() && c.has(Candidacy::HAS_LOOP));
        assert_eq!(c.sends(), 0);
    }

    #[test]
    fn a_managed_store_anywhere_takes_candidacy_away() {
        let stores = [
            I::StoreReceiverVariable(0),
            I::PopStoreReceiverVariable(1),
            I::StoreOuterTemporary { level: 1, index: 0 },
            I::PopStoreOuterTemporary { level: 1, index: 0 },
            I::StoreGlobal(0),
            I::PopStoreGlobal(0),
        ];
        for store in stores {
            let m = method(&[I::PushNil, store, I::ReturnMethod], vec![Literal::Nil]);
            let c = candidacy(&m);
            assert!(!c.has(Candidacy::NO_MANAGED_STORE), "{store:?}");
            assert!(!c.may_speculate(), "{store:?}");
            assert!(c.has(Candidacy::NO_THIS_CONTEXT) && c.has(Candidacy::PRIMITIVE_OK));
            // Inside a block the store counts the same.
            let b = method(
                &[
                    I::CreateBlock {
                        block: 0,
                        copied: 0,
                    },
                    I::ReturnMethod,
                ],
                vec![block(
                    &[I::PushNil, store, I::ReturnBlock],
                    vec![Literal::Nil],
                )],
            );
            assert!(
                !candidacy(&b).has(Candidacy::NO_MANAGED_STORE),
                "{store:?} in a block"
            );
        }
        // A receiver-variable store clears NO_RECEIVER_READ too; a binding store does not.
        let rv = candidacy(&method(
            &[I::PushNil, I::StoreReceiverVariable(0), I::ReturnMethod],
            vec![],
        ));
        assert!(!rv.has(Candidacy::NO_RECEIVER_READ));
        let g = candidacy(&method(
            &[I::PushNil, I::StoreGlobal(0), I::ReturnMethod],
            vec![Literal::Global("Transcript".into())],
        ));
        assert!(g.has(Candidacy::NO_RECEIVER_READ));
    }

    #[test]
    fn this_context_and_receiver_reads_are_told_apart() {
        let tc = candidacy(&method(&[I::PushThisContext, I::ReturnMethod], vec![]));
        assert_eq!(tc.bits(), ALL_CLEAN & !Candidacy::NO_THIS_CONTEXT);
        assert!(!tc.may_speculate());
        // A read of an instance variable keeps the method a candidate for tag-1 and class
        // receivers (C.1) but withdraws the ordinary-receiver admission.
        let rr = candidacy(&method(
            &[I::PushReceiverVariable(2), I::ReturnMethod],
            vec![],
        ));
        assert_eq!(rr.bits(), ALL_CLEAN & !Candidacy::NO_RECEIVER_READ);
        assert!(rr.may_speculate());
        // Through a nested block of a block, depth first.
        let nested = method(
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            vec![block(
                &[
                    I::CreateBlock {
                        block: 0,
                        copied: 0,
                    },
                    I::ReturnBlock,
                ],
                vec![block(&[I::PushThisContext, I::ReturnBlock], vec![])],
            )],
        );
        assert!(!candidacy(&nested).has(Candidacy::NO_THIS_CONTEXT));
    }

    #[test]
    fn a_push_of_self_reads_the_receiver_but_its_return_does_not() {
        // Slice WS-L1.6 (D51; C9.1's row 5): a push of `self` clears NO_RECEIVER_READ — a send to
        // `self`, `self` passed on as an argument, `self` a block answers or returns non-locally,
        // in the method or any of its blocks — and the method stays a candidate for tag-1, class
        // and immediate receivers.
        let read = Candidacy::NO_RECEIVER_READ;
        let send_to_self = method(
            &[
                I::PushSelf,
                I::Send {
                    selector: 0,
                    arity: 0,
                },
                I::ReturnMethod,
            ],
            vec![Literal::Symbol("next".into())],
        );
        let passed_on = method(
            &[
                I::PushLiteral(0),
                I::PushSelf,
                I::Send {
                    selector: 1,
                    arity: 1,
                },
                I::ReturnMethod,
            ],
            vec![Literal::Nil, Literal::Symbol("add:".into())],
        );
        let in_a_block = method(
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            vec![block(
                &[
                    I::PushSelf,
                    I::Send {
                        selector: 0,
                        arity: 0,
                    },
                    I::ReturnBlock,
                ],
                vec![Literal::Symbol("peek".into())],
            )],
        );
        let block_answers_self = method(
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            vec![block(&[I::PushSelf, I::ReturnBlock], vec![])],
        );
        let sent_then_returned = method(
            &[
                I::PushSelf,
                I::Send {
                    selector: 0,
                    arity: 0,
                },
                I::Pop,
                I::PushSelf,
                I::ReturnMethod,
            ],
            vec![Literal::Symbol("next".into())],
        );
        // `[ ^ self ]`, a real block's non-local return (`returnNonLocal`; `returnMethod` is
        // method code only): the rule as measured leaves out the method's own return alone.
        let returned_from_a_block = method(
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            vec![block(&[I::PushSelf, I::ReturnNonLocal], vec![])],
        );
        for (what, m) in [
            ("a send to self", &send_to_self),
            ("self passed on", &passed_on),
            ("a send to self in a block", &in_a_block),
            ("a block answering self", &block_answers_self),
            ("a send to self, then ^ self", &sent_then_returned),
            ("^ self from a real block", &returned_from_a_block),
        ] {
            let c = candidacy(m);
            assert!(!c.has(read), "{what}");
            assert!(
                c.may_speculate(),
                "{what}: still a candidate for other receivers"
            );
        }
        // The method's own `^ self` — `pushSelf` followed directly by `returnMethod`: an explicit
        // one, the implicit one of a method that ends without a return, one in a branch the
        // compiler inlines (`flag ifTrue: [ ^ self ]`) — returns the receiver and reads nothing
        // of it. It keeps the bit, and it is the only push of `self` the rule leaves out.
        let returns_self = method(&[I::PushSelf, I::ReturnMethod], vec![]);
        // `flag ifTrue: [ ^ self ]. ^ nil`: the branch skips `pushSelf` and `returnMethod`.
        let returns_self_in_a_branch = method(
            &[
                I::PushTemporary(0),
                I::JumpIfFalse(2),
                I::PushSelf,
                I::ReturnMethod,
                I::PushNil,
                I::ReturnMethod,
            ],
            vec![],
        );
        for (what, m) in [
            ("^ self", &returns_self),
            ("^ self in an inlined branch", &returns_self_in_a_branch),
        ] {
            let c = candidacy(m);
            assert!(c.has(read), "{what}");
            assert_eq!(c.bits(), ALL_CLEAN, "{what}: nothing else either");
        }
    }

    #[test]
    fn the_methods_own_primitive_decides_primitive_ok() {
        let base = method(&[I::PushSelf, I::ReturnMethod], vec![]);
        assert!(
            candidacy(&base).has(Candidacy::PRIMITIVE_OK),
            "no primitive"
        );
        for ok in [
            EffectCategory::Pure,
            EffectCategory::ImmutableRead,
            EffectCategory::ManagedReadWrite,
        ] {
            let m = with_primitive(base.clone(), "basicAt", ok);
            assert!(candidacy(&m).may_speculate(), "{ok:?}");
        }
        for guard in [
            EffectCategory::ProcessState,
            EffectCategory::Authority,
            EffectCategory::Suspension,
            EffectCategory::IndependentCreation,
            EffectCategory::External,
            EffectCategory::ReflectiveModification,
            EffectCategory::Diagnostics,
            EffectCategory::Unclassified,
        ] {
            let m = with_primitive(base.clone(), "processYield", guard);
            let c = candidacy(&m);
            assert!(
                !c.has(Candidacy::PRIMITIVE_OK) && !c.may_speculate(),
                "{guard:?}"
            );
        }
        // `objectId` is an explicit deny whatever its category (§2.5; E.1's row 15).
        let id = with_primitive(base, "objectId", EffectCategory::ImmutableRead);
        assert!(!candidacy(&id).has(Candidacy::PRIMITIVE_OK));
    }

    #[test]
    fn the_send_count_saturates_and_counts_the_blocks() {
        let send = I::Send {
            selector: 0,
            arity: 0,
        };
        let many: Vec<I> = std::iter::repeat_n(send, 20)
            .chain(std::iter::once(I::ReturnMethod))
            .collect();
        let m = method(&many, vec![Literal::Symbol("foo".into())]);
        assert_eq!(candidacy(&m).sends(), Candidacy::SENDS_MAX);
        let m = method(
            &[
                I::SuperSend {
                    selector: 0,
                    arity: 0,
                },
                I::CreateBlock {
                    block: 1,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            vec![
                Literal::Symbol("foo".into()),
                block(
                    &[send, send, I::ReturnBlock],
                    vec![Literal::Symbol("bar".into())],
                ),
            ],
        );
        assert_eq!(candidacy(&m).sends(), 3);
    }

    #[test]
    fn code_that_does_not_decode_answers_the_conservative_summary() {
        let mut m = method(&[I::ReturnMethod], vec![]);
        m.bytecodes = vec![0xFF];
        assert_eq!(candidacy(&m), Candidacy::NONE);
        assert!(!Candidacy::NONE.may_speculate());
        assert_eq!(Candidacy::NONE.sends(), 0);
    }
}
