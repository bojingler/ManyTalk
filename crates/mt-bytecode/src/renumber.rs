//! The numbers of receiver variables in compiled code under a changed class layout (§28.3; slice
//! WS-LY2): the slot numbers of `pushReceiverVariable`, `storeReceiverVariable` and
//! `popStoreReceiverVariable` rewritten by the class's [`SlotMap`], in place of a compilation.
//!
//! # What holds
//!
//! - **Every instruction keeps its `pc` and its length**, so no jump, no frame's `pc` and no
//!   compiled send's continuation moves: the number is written into the bytes that are there.
//! - **The answer is the compiler's.** Where every old and new number fits one byte, the bytes are
//!   those that the compiler writes for the same source under the new layout (the corpus's methods
//!   against `mt-compiler`, `mt-boot/tests/renumber.rs`). A number that had the `ext` prefix keeps
//!   it, with zero in it where the new number fits one byte: it means the same.
//! - **Where no number can stand, the access goes by name**: the variable is removed, or its number
//!   has passed 255 and the instruction has one operand byte. Its opcode becomes the one that
//!   looks the variable up, and its operand the entry that `by_name` answers. Such an instruction
//!   keeps its bytes at every later change; what its entry names is the session's to follow.
//! - Code that no number changes in is answered as `None`, and nothing is allocated for it.
//!
//! Each method is renumbered by the map of the class it was **compiled for**, and a block by its
//! home method's: an inherited method runs on instances of subclasses too, whose layouts begin with
//! that class's (`mt_core::reshape`, invariant 4).

use std::fmt;

use mt_core::reshape::{SlotMap, To};

use crate::{DecodeError, Instruction, Opcode};

/// Why code cannot be renumbered. Nothing was changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenumberError {
    /// The bytes at `pc` are no instruction.
    Decode {
        /// Where.
        pc: usize,
        /// What is wrong.
        error: DecodeError,
    },
    /// The code names a variable that the layout it was compiled for has not.
    NoSuchVariable {
        /// Where.
        pc: usize,
        /// The number.
        slot: u32,
        /// How many variables the layout had.
        variables: u32,
    },
    /// The variable has to go by name, and the class's list has no entry left for it.
    NoEntry {
        /// Where.
        pc: usize,
        /// The variable's number before the change.
        slot: u32,
    },
}

impl fmt::Display for RenumberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenumberError::Decode { pc, error } => write!(f, "at pc {pc}: {error}"),
            RenumberError::NoSuchVariable {
                pc,
                slot,
                variables,
            } => write!(
                f,
                "at pc {pc}: receiver variable {slot} does not exist ({variables} instance \
                 variables)"
            ),
            RenumberError::NoEntry { pc, slot } => write!(
                f,
                "at pc {pc}: receiver variable {slot} has to be found by its name, and its class \
                 has 256 such variables already"
            ),
        }
    }
}

impl std::error::Error for RenumberError {}

/// The number of a receiver-variable instruction.
fn number(instruction: Instruction) -> Option<u16> {
    match instruction {
        Instruction::PushReceiverVariable(n)
        | Instruction::StoreReceiverVariable(n)
        | Instruction::PopStoreReceiverVariable(n) => Some(n),
        _ => None,
    }
}

/// The opcode that does by name what `opcode` does by number.
fn named(opcode: Opcode) -> Opcode {
    match opcode {
        Opcode::PushReceiverVariable => Opcode::PushReceiverVariableByName,
        Opcode::StoreReceiverVariable => Opcode::StoreReceiverVariableByName,
        Opcode::PopStoreReceiverVariable => Opcode::PopStoreReceiverVariableByName,
        other => unreachable!("{} names no receiver variable", other.mnemonic()),
    }
}

/// The bytecodes `code`, compiled for the class of `map`, under its new layout: `None` where no
/// number changes, else bytes of the same length with every instruction where it was. `by_name`
/// answers, for the old number of a variable that no number can name, its entry in the class's
/// list, or `None` where the list is full.
pub fn renumber(
    code: &[u8],
    map: &SlotMap,
    by_name: &mut dyn FnMut(u32) -> Option<u8>,
) -> Result<Option<Vec<u8>>, RenumberError> {
    let mut out: Option<Vec<u8>> = None;
    let mut pc = 0;
    while pc < code.len() {
        let (instruction, next) =
            Instruction::decode(code, pc).map_err(|error| RenumberError::Decode { pc, error })?;
        if let Some(slot) = number(instruction).map(u32::from) {
            if slot >= map.old_named() {
                return Err(RenumberError::NoSuchVariable {
                    pc,
                    slot,
                    variables: map.old_named(),
                });
            }
            // The opcode and its operand are the instruction's last two bytes, whatever its prefix.
            let (opcode, prefixed) = (next - 2, next - pc > 2);
            match map.named(slot) {
                To::At(new) if new == slot => {}
                To::At(new) if prefixed || new <= 0xFF => {
                    let [low, high] = (new as u16).to_le_bytes();
                    let out = out.get_or_insert_with(|| code.to_vec());
                    out[opcode + 1] = low;
                    if prefixed {
                        out[pc + 1] = high;
                    }
                }
                To::At(_) | To::Gone => {
                    let entry = by_name(slot).ok_or(RenumberError::NoEntry { pc, slot })?;
                    let out = out.get_or_insert_with(|| code.to_vec());
                    out[opcode] = named(instruction.opcode()) as u8;
                    out[opcode + 1] = entry;
                    if prefixed {
                        out[pc + 1] = 0;
                    }
                }
            }
        }
        pc = next;
    }
    Ok(out)
}

/// Calls `f` with the number of every receiver variable that `code` names by its number, as often
/// as it does; stops at bytes that are no instruction.
pub fn variables_used(code: &[u8], f: &mut dyn FnMut(u32)) {
    each(code, |instruction| {
        number(instruction)
            .map(u32::from)
            .into_iter()
            .for_each(&mut *f);
    });
}

/// Calls `f` with the entry of every receiver variable that `code` goes to by name.
pub fn entries_used(code: &[u8], f: &mut dyn FnMut(u16)) {
    each(code, |instruction| {
        instruction.by_name().into_iter().for_each(&mut *f);
    });
}

fn each(code: &[u8], mut f: impl FnMut(Instruction)) {
    let mut pc = 0;
    while let Ok((instruction, next)) = Instruction::decode(code, pc) {
        f(instruction);
        pc = next;
    }
}

#[cfg(test)]
mod tests {
    use mt_core::reshape::testing::known_changes;
    use mt_core::reshape::{LayoutChange, Var};
    use mt_core::{ClassIndex, Xorshift64Star};

    use super::*;
    use crate::SpecialSelector;
    use Instruction as I;

    fn class() -> ClassIndex {
        ClassIndex::new(7).unwrap()
    }

    /// The map between two layouts of one class, a variable named by its number.
    fn map(old: &[u32], new: &[u32]) -> SlotMap {
        let vars = |layout: &[u32]| {
            layout
                .iter()
                .map(|n| Var::new(class(), format!("v{n}")))
                .collect()
        };
        SlotMap::of(LayoutChange {
            class: class(),
            superclass: None,
            ephemeron: false,
            old: vars(old),
            new: vars(new),
            renamed: Vec::new(),
        })
        .unwrap()
    }

    fn code(instructions: &[I]) -> Vec<u8> {
        let mut out = Vec::new();
        instructions.iter().for_each(|i| i.encode(&mut out));
        out
    }

    fn no_names(slot: u32) -> Option<u8> {
        panic!("variable {slot} has a number")
    }

    #[test]
    fn numbers_follow_their_variables() {
        let before = code(&[
            I::PushReceiverVariable(0),
            I::PushLiteral(0),
            I::SendSpecial(SpecialSelector::Plus),
            I::StoreReceiverVariable(1),
            I::JumpIfTrue(2),
            I::PopStoreReceiverVariable(2),
            I::PushTemporary(0),
            I::ReturnMethod,
        ]);
        let after = renumber(&before, &map(&[0, 1, 2], &[2, 9, 0, 1]), &mut no_names);
        let expected = code(&[
            I::PushReceiverVariable(2),
            I::PushLiteral(0),
            I::SendSpecial(SpecialSelector::Plus),
            I::StoreReceiverVariable(3),
            I::JumpIfTrue(2),
            I::PopStoreReceiverVariable(0),
            I::PushTemporary(0),
            I::ReturnMethod,
        ]);
        assert_eq!(after, Ok(Some(expected)));
    }

    /// A variable added at the end, and one removed that the code does not use, change nothing.
    #[test]
    fn code_without_a_changed_number_stays() {
        let before = code(&[I::PushReceiverVariable(1), I::ReturnMethod]);
        for new in [&[0, 1, 2, 3][..], &[0, 1]] {
            let map = map(&[0, 1, 2], new);
            assert_eq!(renumber(&before, &map, &mut no_names), Ok(None));
        }
    }

    #[test]
    fn a_removed_variable_goes_by_name() {
        let before = code(&[
            I::PushReceiverVariable(1),
            I::StoreReceiverVariable(1),
            I::PopStoreReceiverVariable(1),
            I::PushReceiverVariable(2),
        ]);
        let mut asked = Vec::new();
        let after = renumber(&before, &map(&[0, 1, 2], &[0, 2]), &mut |slot| {
            asked.push(slot);
            Some(5)
        });
        let expected = code(&[
            I::PushReceiverVariableByName(5),
            I::StoreReceiverVariableByName(5),
            I::PopStoreReceiverVariableByName(5),
            I::PushReceiverVariable(1),
        ]);
        assert_eq!(after, Ok(Some(expected.clone())));
        assert_eq!(asked, [1, 1, 1]);
        let mut entries = Vec::new();
        entries_used(&expected, &mut |entry| entries.push(entry));
        assert_eq!(entries, [5, 5, 5]);
        let mut used = Vec::new();
        variables_used(&expected, &mut |slot| used.push(slot));
        assert_eq!(used, [1], "an access by name has no number");
        // What goes by name keeps its bytes at the next change, whatever that one moves.
        let moved = map(&[0, 2], &[2, 0]);
        let again = renumber(&expected, &moved, &mut no_names).unwrap().unwrap();
        assert_eq!(again[..6], expected[..6]);
        assert_eq!(again[6..], [Opcode::PushReceiverVariable as u8, 0]);
    }

    /// 254 to 257 variables and one before them all: what has one byte goes by name from 256 on,
    /// what has the prefix has room for every number, and back again.
    #[test]
    fn numbers_around_one_byte() {
        for n in 254..=257u32 {
            let old: Vec<u32> = (0..n).collect();
            let new: Vec<u32> = std::iter::once(1000).chain(0..n).collect();
            let wider = map(&old, &new);
            for slot in 250..n {
                let before = code(&[I::PushReceiverVariable(slot as u16), I::ReturnMethod]);
                let after = renumber(&before, &wider, &mut |_| Some(3))
                    .unwrap()
                    .unwrap();
                assert_eq!(after.len(), before.len());
                let (instruction, next) = Instruction::decode(&after, 0).unwrap();
                assert_eq!(next, before.len() - 1);
                let expected = if slot == 255 {
                    I::PushReceiverVariableByName(3)
                } else {
                    I::PushReceiverVariable(slot as u16 + 1)
                };
                assert_eq!(instruction, expected, "slot {slot} of {n}");
                if slot != 255 {
                    let back = renumber(&after, &map(&new, &old), &mut no_names);
                    assert_eq!(back, Ok(Some(before)), "slot {slot} of {n} and back");
                }
            }
        }
        // From two bytes to one, and gone: the prefix stays with zero in it.
        let old: Vec<u32> = (0..300).collect();
        let before = code(&[
            I::PushReceiverVariable(299),
            I::PopStoreReceiverVariable(298),
        ]);
        let after = renumber(&before, &map(&old, &[7, 299]), &mut |_| Some(9));
        let push = [0xF0, 0, 0, Opcode::PushReceiverVariable as u8, 1];
        let store = [0xF0, 0, 0, Opcode::PopStoreReceiverVariableByName as u8, 9];
        assert_eq!(after, Ok(Some([push, store].concat())));
    }

    #[test]
    fn what_cannot_be_renumbered_is_refused() {
        let gone = map(&[0, 1], &[0]);
        let push = code(&[I::PushSelf, I::PushReceiverVariable(1)]);
        assert_eq!(
            renumber(&push, &gone, &mut |_| None),
            Err(RenumberError::NoEntry { pc: 1, slot: 1 })
        );
        let beyond = code(&[I::PushReceiverVariable(2)]);
        assert_eq!(
            renumber(&beyond, &gone, &mut no_names),
            Err(RenumberError::NoSuchVariable {
                pc: 0,
                slot: 2,
                variables: 2
            })
        );
        assert_eq!(
            renumber(&[0x05, 0x77], &gone, &mut no_names),
            Err(RenumberError::Decode {
                pc: 1,
                error: DecodeError::UnknownOpcode(0x77)
            })
        );
    }

    /// Random code under random changes, against an interpretation that knows each variable by
    /// itself: every instruction stays where it was, an access reaches the variable it reached
    /// before, and it goes by name exactly where that variable is gone.
    #[test]
    fn random_code_reaches_the_variables_it_reached() {
        let mut rng = Xorshift64Star::new(0x4C59_0002);
        let (mut moved, mut by_name) = (0, 0);
        for _ in 0..2_000 {
            for known in known_changes(&mut rng, 4) {
                let map = SlotMap::of(known.change).unwrap();
                let n = map.old_named();
                let instructions: Vec<I> = (0..12)
                    .map(|_| {
                        let slot = rng.next_below(u64::from(n.max(1))) as u16;
                        match rng.next_below(6) {
                            0 if n > 0 => I::PushReceiverVariable(slot),
                            1 if n > 0 => I::StoreReceiverVariable(slot),
                            2 if n > 0 => I::PopStoreReceiverVariable(slot),
                            3 => I::PushLiteral(rng.next_below(600) as u16),
                            4 => I::Jump(rng.next_below(9) as u16),
                            _ => I::PushTemporary(slot),
                        }
                    })
                    .collect();
                let before = code(&instructions);
                let after = renumber(&before, &map, &mut |slot| Some(slot as u8)).unwrap();
                assert_eq!(after.is_none(), after.as_ref().is_none_or(|a| *a == before));
                let after = after.unwrap_or_else(|| before.clone());
                let (was, is) = (
                    Instruction::decode_all(&before).unwrap(),
                    Instruction::decode_all(&after).unwrap(),
                );
                assert_eq!(was.len(), is.len());
                for ((pc, old), (at, new)) in was.into_iter().zip(is) {
                    assert_eq!(pc, at);
                    let Some(slot) = number(old) else {
                        assert_eq!(old, new);
                        continue;
                    };
                    match known.went[usize::from(slot)] {
                        Some(to) => {
                            assert_eq!(number(new), Some(to as u16));
                            assert_eq!(new.opcode(), old.opcode());
                            moved += usize::from(to != u32::from(slot));
                        }
                        None => {
                            assert_eq!(new.by_name(), Some(slot));
                            assert_eq!(new.at_slot(slot), old);
                            by_name += 1;
                        }
                    }
                }
            }
        }
        assert!(moved > 1_000 && by_name > 300, "{moved} {by_name}");
    }
}
