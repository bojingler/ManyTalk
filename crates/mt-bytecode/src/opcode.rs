//! The instruction set and its byte encoding.
//!
//! Every instruction is one opcode byte followed by its operand bytes:
//!
//! | Layout | Instructions |
//! |---|---|
//! | no operand | `pushSelf`, `pushNil`, `pushTrue`, `pushFalse`, `pushThisContext`, `returnMethod`, `returnBlock`, `returnNonLocal`, `pop`, `dup` |
//! | one byte | `pushReceiverVariable`, `pushTemporary`, `pushLiteral`, `pushGlobal`, the `store`/`popStore` forms of those, `popBindTemporary`, `sendSpecial` |
//! | two bytes | `pushOuterTemporary level index`, `storeOuterTemporary`, `popStoreOuterTemporary`, `send selector arity`, `superSend selector arity`, `createBlock block copied` |
//! | u16 LE | `jump`, `jumpIfTrue`, `jumpIfFalse`, `jumpBackward` (distance from the end of the instruction) |
//!
//! Byte operands are extended by the prefix `ext hi1 hi2`: the first byte operand of the
//! following instruction becomes `hi1 * 256 + lo`, the second `hi2 * 256 + lo`. The prefix
//! and the instruction it extends form one instruction for jump targets and disassembly. A
//! prefix before an instruction without byte operands is a decoding error, as is a non-zero
//! `hi2` before an instruction with a single operand.
//!
//! **Three instructions no image carries** (§28.3; ADR-005's amendment of slice WS-LY2):
//! `pushReceiverVariableByName`, `storeReceiverVariableByName` and
//! `popStoreReceiverVariableByName` stand where a changed class layout left no number for a
//! receiver variable (`crate::renumber`). Their byte is an entry of the list of variables that the
//! session keeps for the class the code was compiled for, so they mean something in that session
//! alone: no compiler writes them, the verifier refuses them, and no image is saved with one.
//!
//! Safepoints (ADR-002, ADR-003, ADR-006 hook 3) are every send — `send`, `superSend` and
//! `sendSpecial`, whose fast path falls back to an ordinary send — and `jumpBackward`.
//! Nothing else may suspend, so a loop without a send still reaches a safepoint once per
//! iteration.

use std::fmt;

/// The opcode byte of every instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Opcode {
    /// Push instance variable `n` of the receiver.
    PushReceiverVariable = 0x00,
    /// Push temporary slot `n` of the current frame.
    PushTemporary = 0x01,
    /// Push temporary `index` of the frame `level` lexical scopes out.
    PushOuterTemporary = 0x02,
    /// Push literal `n` (never a block or a binding literal).
    PushLiteral = 0x03,
    /// Push the value of the global or class-variable binding at literal `n`.
    PushGlobal = 0x04,
    /// Push the receiver.
    PushSelf = 0x05,
    /// Push `nil`.
    PushNil = 0x06,
    /// Push `true`.
    PushTrue = 0x07,
    /// Push `false`.
    PushFalse = 0x08,
    /// Push a lazy `ContextRef` for the current frame.
    PushThisContext = 0x09,
    /// Push the receiver's variable that entry `n` of the class's list names (this session's
    /// alone; see the module documentation).
    PushReceiverVariableByName = 0x0A,
    /// Store the top of stack into instance variable `n`, keeping it on the stack.
    StoreReceiverVariable = 0x10,
    /// Store the top of stack into temporary `n`, keeping it on the stack.
    StoreTemporary = 0x11,
    /// Store the top of stack into an outer temporary, keeping it on the stack.
    StoreOuterTemporary = 0x12,
    /// Store the top of stack into the binding at literal `n`, keeping it on the stack.
    StoreGlobal = 0x13,
    /// Store the top of stack into the receiver's variable that entry `n` names, keeping it on the
    /// stack (this session's alone).
    StoreReceiverVariableByName = 0x14,
    /// Pop the top of stack into instance variable `n`.
    PopStoreReceiverVariable = 0x18,
    /// Pop the top of stack into temporary `n`.
    PopStoreTemporary = 0x19,
    /// Pop the top of stack into an outer temporary.
    PopStoreOuterTemporary = 0x1A,
    /// Pop the top of stack into the binding at literal `n`.
    PopStoreGlobal = 0x1B,
    /// Pop the top of stack to initialise the immutable binding in temporary slot `n` (an
    /// inlined binding-block parameter or loop variable); never a rebinding.
    PopBindTemporary = 0x1C,
    /// Pop the top of stack into the receiver's variable that entry `n` names (this session's
    /// alone).
    PopStoreReceiverVariableByName = 0x1D,
    /// Send the selector at literal `n` with `arity` arguments. Safepoint.
    Send = 0x20,
    /// Send to `super` the selector at literal `n` with `arity` arguments. Safepoint.
    SuperSend = 0x21,
    /// Send special selector `n` (see [`SpecialSelector`]) with its fixed arity; the
    /// interpreter may use a fast path and otherwise performs an ordinary send. Safepoint.
    SendSpecial = 0x22,
    /// Jump forward `d` bytes from the end of the instruction.
    Jump = 0x30,
    /// Pop; jump forward `d` bytes if the value was `true`.
    JumpIfTrue = 0x31,
    /// Pop; jump forward `d` bytes if the value was `false`.
    JumpIfFalse = 0x32,
    /// Jump backward `d` bytes from the end of the instruction. Safepoint.
    JumpBackward = 0x33,
    /// Return the top of stack from the method (only in method code).
    ReturnMethod = 0x40,
    /// Return the top of stack from the block (only in block code).
    ReturnBlock = 0x41,
    /// Return the top of stack from the block's home method (`^` inside a block); the
    /// runtime checks the home descriptor and signals `CannotReturn` (§5.4, §6.8.8).
    ReturnNonLocal = 0x42,
    /// Pop `copied` values and push a closure over the `CompiledBlock` at literal `n`.
    CreateBlock = 0x50,
    /// Discard the top of stack.
    Pop = 0x60,
    /// Duplicate the top of stack.
    Dup = 0x61,
    /// Operand extension prefix; see the module documentation.
    Ext = 0xF0,
}

/// The opcode of each byte, `None` where the byte is no opcode ([`Opcode::from_byte`]), built from
/// [`Opcode::ALL`] at compile time.
const OPCODE_OF_BYTE: [Option<Opcode>; 256] = {
    let mut table = [None; 256];
    let mut i = 0;
    while i < Opcode::ALL.len() {
        table[Opcode::ALL[i] as usize] = Some(Opcode::ALL[i]);
        i += 1;
    }
    table
};

/// The opcode bytes as constants, for [`Instruction::decode_inline`]'s match.
mod byte {
    use super::Opcode;

    pub(super) const PUSH_RECEIVER_VARIABLE: u8 = Opcode::PushReceiverVariable as u8;
    pub(super) const PUSH_TEMPORARY: u8 = Opcode::PushTemporary as u8;
    pub(super) const PUSH_OUTER_TEMPORARY: u8 = Opcode::PushOuterTemporary as u8;
    pub(super) const PUSH_LITERAL: u8 = Opcode::PushLiteral as u8;
    pub(super) const PUSH_GLOBAL: u8 = Opcode::PushGlobal as u8;
    pub(super) const PUSH_SELF: u8 = Opcode::PushSelf as u8;
    pub(super) const PUSH_NIL: u8 = Opcode::PushNil as u8;
    pub(super) const PUSH_TRUE: u8 = Opcode::PushTrue as u8;
    pub(super) const PUSH_FALSE: u8 = Opcode::PushFalse as u8;
    pub(super) const PUSH_THIS_CONTEXT: u8 = Opcode::PushThisContext as u8;
    pub(super) const STORE_RECEIVER_VARIABLE: u8 = Opcode::StoreReceiverVariable as u8;
    pub(super) const STORE_TEMPORARY: u8 = Opcode::StoreTemporary as u8;
    pub(super) const STORE_OUTER_TEMPORARY: u8 = Opcode::StoreOuterTemporary as u8;
    pub(super) const STORE_GLOBAL: u8 = Opcode::StoreGlobal as u8;
    pub(super) const POP_STORE_RECEIVER_VARIABLE: u8 = Opcode::PopStoreReceiverVariable as u8;
    pub(super) const POP_STORE_TEMPORARY: u8 = Opcode::PopStoreTemporary as u8;
    pub(super) const POP_STORE_OUTER_TEMPORARY: u8 = Opcode::PopStoreOuterTemporary as u8;
    pub(super) const POP_STORE_GLOBAL: u8 = Opcode::PopStoreGlobal as u8;
    pub(super) const POP_BIND_TEMPORARY: u8 = Opcode::PopBindTemporary as u8;
    pub(super) const SEND: u8 = Opcode::Send as u8;
    pub(super) const SUPER_SEND: u8 = Opcode::SuperSend as u8;
    pub(super) const SEND_SPECIAL: u8 = Opcode::SendSpecial as u8;
    pub(super) const JUMP: u8 = Opcode::Jump as u8;
    pub(super) const JUMP_IF_TRUE: u8 = Opcode::JumpIfTrue as u8;
    pub(super) const JUMP_IF_FALSE: u8 = Opcode::JumpIfFalse as u8;
    pub(super) const JUMP_BACKWARD: u8 = Opcode::JumpBackward as u8;
    pub(super) const RETURN_METHOD: u8 = Opcode::ReturnMethod as u8;
    pub(super) const RETURN_BLOCK: u8 = Opcode::ReturnBlock as u8;
    pub(super) const RETURN_NON_LOCAL: u8 = Opcode::ReturnNonLocal as u8;
    pub(super) const CREATE_BLOCK: u8 = Opcode::CreateBlock as u8;
    pub(super) const POP: u8 = Opcode::Pop as u8;
    pub(super) const DUP: u8 = Opcode::Dup as u8;
}

/// How many operand bytes follow an opcode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperandLayout {
    /// No operand.
    None,
    /// One byte operand (extensible).
    Byte,
    /// Two byte operands (extensible).
    TwoBytes,
    /// A little-endian `u16` jump distance (not extensible).
    Jump,
}

impl Opcode {
    /// All opcodes, in numeric order.
    pub const ALL: [Opcode; 36] = [
        Opcode::PushReceiverVariable,
        Opcode::PushTemporary,
        Opcode::PushOuterTemporary,
        Opcode::PushLiteral,
        Opcode::PushGlobal,
        Opcode::PushSelf,
        Opcode::PushNil,
        Opcode::PushTrue,
        Opcode::PushFalse,
        Opcode::PushThisContext,
        Opcode::PushReceiverVariableByName,
        Opcode::StoreReceiverVariable,
        Opcode::StoreTemporary,
        Opcode::StoreOuterTemporary,
        Opcode::StoreGlobal,
        Opcode::StoreReceiverVariableByName,
        Opcode::PopStoreReceiverVariable,
        Opcode::PopStoreTemporary,
        Opcode::PopStoreOuterTemporary,
        Opcode::PopStoreGlobal,
        Opcode::PopBindTemporary,
        Opcode::PopStoreReceiverVariableByName,
        Opcode::Send,
        Opcode::SuperSend,
        Opcode::SendSpecial,
        Opcode::Jump,
        Opcode::JumpIfTrue,
        Opcode::JumpIfFalse,
        Opcode::JumpBackward,
        Opcode::ReturnMethod,
        Opcode::ReturnBlock,
        Opcode::ReturnNonLocal,
        Opcode::CreateBlock,
        Opcode::Pop,
        Opcode::Dup,
        Opcode::Ext,
    ];

    /// The opcode for a byte, if the byte is one: a load from a table of the 256 bytes (slice
    /// WS-T0; a search of [`Opcode::ALL`] before).
    #[inline]
    pub fn from_byte(byte: u8) -> Option<Opcode> {
        OPCODE_OF_BYTE[usize::from(byte)]
    }

    /// The operand layout.
    pub fn operand_layout(self) -> OperandLayout {
        use Opcode::*;
        match self {
            PushSelf | PushNil | PushTrue | PushFalse | PushThisContext | ReturnMethod
            | ReturnBlock | ReturnNonLocal | Pop | Dup => OperandLayout::None,
            PushReceiverVariable
            | PushTemporary
            | PushLiteral
            | PushGlobal
            | StoreReceiverVariable
            | StoreTemporary
            | StoreGlobal
            | PopStoreReceiverVariable
            | PopStoreTemporary
            | PopStoreGlobal
            | PopBindTemporary
            | PushReceiverVariableByName
            | StoreReceiverVariableByName
            | PopStoreReceiverVariableByName
            | SendSpecial => OperandLayout::Byte,
            PushOuterTemporary
            | StoreOuterTemporary
            | PopStoreOuterTemporary
            | Send
            | SuperSend
            | CreateBlock
            | Ext => OperandLayout::TwoBytes,
            Jump | JumpIfTrue | JumpIfFalse | JumpBackward => OperandLayout::Jump,
        }
    }

    /// The mnemonic used by the disassembler.
    pub fn mnemonic(self) -> &'static str {
        use Opcode::*;
        match self {
            PushReceiverVariable => "pushReceiverVariable",
            PushTemporary => "pushTemporary",
            PushOuterTemporary => "pushOuterTemporary",
            PushLiteral => "pushLiteral",
            PushGlobal => "pushGlobal",
            PushSelf => "pushSelf",
            PushNil => "pushNil",
            PushTrue => "pushTrue",
            PushFalse => "pushFalse",
            PushThisContext => "pushThisContext",
            StoreReceiverVariable => "storeReceiverVariable",
            StoreTemporary => "storeTemporary",
            StoreOuterTemporary => "storeOuterTemporary",
            StoreGlobal => "storeGlobal",
            PopStoreReceiverVariable => "popStoreReceiverVariable",
            PopStoreTemporary => "popStoreTemporary",
            PopStoreOuterTemporary => "popStoreOuterTemporary",
            PopStoreGlobal => "popStoreGlobal",
            PopBindTemporary => "popBindTemporary",
            PushReceiverVariableByName => "pushReceiverVariableByName",
            StoreReceiverVariableByName => "storeReceiverVariableByName",
            PopStoreReceiverVariableByName => "popStoreReceiverVariableByName",
            Send => "send",
            SuperSend => "superSend",
            SendSpecial => "sendSpecial",
            Jump => "jump",
            JumpIfTrue => "jumpIfTrue",
            JumpIfFalse => "jumpIfFalse",
            JumpBackward => "jumpBackward",
            ReturnMethod => "returnMethod",
            ReturnBlock => "returnBlock",
            ReturnNonLocal => "returnNonLocal",
            CreateBlock => "createBlock",
            Pop => "pop",
            Dup => "dup",
            Ext => "ext",
        }
    }
}

/// The arithmetic and comparison selectors with a dedicated send instruction.
///
/// The interpreter may evaluate them directly for immediate operands; when the fast path
/// does not apply it performs an ordinary send of the same selector, so a special send is
/// semantically a send and a safepoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SpecialSelector {
    /// `+`
    Plus = 0,
    /// `-`
    Minus = 1,
    /// `*`
    Times = 2,
    /// `/`
    Divide = 3,
    /// `//`
    IntegerDivide = 4,
    /// `\\`
    Modulo = 5,
    /// `<`
    Less = 6,
    /// `>`
    Greater = 7,
    /// `<=`
    LessOrEqual = 8,
    /// `>=`
    GreaterOrEqual = 9,
    /// `=`
    Equal = 10,
    /// `~=`
    NotEqual = 11,
    /// `==`
    Identical = 12,
    /// `~~`
    NotIdentical = 13,
}

impl SpecialSelector {
    /// All special selectors in index order.
    pub const ALL: [SpecialSelector; 14] = [
        SpecialSelector::Plus,
        SpecialSelector::Minus,
        SpecialSelector::Times,
        SpecialSelector::Divide,
        SpecialSelector::IntegerDivide,
        SpecialSelector::Modulo,
        SpecialSelector::Less,
        SpecialSelector::Greater,
        SpecialSelector::LessOrEqual,
        SpecialSelector::GreaterOrEqual,
        SpecialSelector::Equal,
        SpecialSelector::NotEqual,
        SpecialSelector::Identical,
        SpecialSelector::NotIdentical,
    ];

    /// The selector text.
    pub fn selector(self) -> &'static str {
        use SpecialSelector::*;
        match self {
            Plus => "+",
            Minus => "-",
            Times => "*",
            Divide => "/",
            IntegerDivide => "//",
            Modulo => "\\\\",
            Less => "<",
            Greater => ">",
            LessOrEqual => "<=",
            GreaterOrEqual => ">=",
            Equal => "=",
            NotEqual => "~=",
            Identical => "==",
            NotIdentical => "~~",
        }
    }

    /// The special selector for a selector text, if there is one.
    pub fn from_selector(selector: &str) -> Option<SpecialSelector> {
        SpecialSelector::ALL
            .iter()
            .copied()
            .find(|s| s.selector() == selector)
    }

    /// The special selector with a given index.
    pub fn from_index(index: u16) -> Option<SpecialSelector> {
        SpecialSelector::ALL.get(usize::from(index)).copied()
    }

    /// The operand byte.
    pub fn index(self) -> u16 {
        self as u16
    }

    /// Number of arguments; every special selector is binary.
    pub const fn arity(self) -> u16 {
        1
    }
}

/// A decoded instruction with its operands widened to `u16`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instruction {
    /// `pushReceiverVariable n`
    PushReceiverVariable(u16),
    /// `pushTemporary n`
    PushTemporary(u16),
    /// `pushOuterTemporary level index`
    PushOuterTemporary {
        /// Number of lexical scopes out (at least 1).
        level: u16,
        /// Temporary slot in that scope.
        index: u16,
    },
    /// `pushLiteral n`
    PushLiteral(u16),
    /// `pushGlobal n`
    PushGlobal(u16),
    /// `pushSelf`
    PushSelf,
    /// `pushNil`
    PushNil,
    /// `pushTrue`
    PushTrue,
    /// `pushFalse`
    PushFalse,
    /// `pushThisContext`
    PushThisContext,
    /// `storeReceiverVariable n`
    StoreReceiverVariable(u16),
    /// `storeTemporary n`
    StoreTemporary(u16),
    /// `storeOuterTemporary level index`
    StoreOuterTemporary {
        /// Number of lexical scopes out (at least 1).
        level: u16,
        /// Temporary slot in that scope.
        index: u16,
    },
    /// `storeGlobal n`
    StoreGlobal(u16),
    /// `popStoreReceiverVariable n`
    PopStoreReceiverVariable(u16),
    /// `popStoreTemporary n`
    PopStoreTemporary(u16),
    /// `popStoreOuterTemporary level index`
    PopStoreOuterTemporary {
        /// Number of lexical scopes out (at least 1).
        level: u16,
        /// Temporary slot in that scope.
        index: u16,
    },
    /// `popStoreGlobal n`
    PopStoreGlobal(u16),
    /// `popBindTemporary n`
    PopBindTemporary(u16),
    /// `pushReceiverVariableByName entry`
    PushReceiverVariableByName(u16),
    /// `storeReceiverVariableByName entry`
    StoreReceiverVariableByName(u16),
    /// `popStoreReceiverVariableByName entry`
    PopStoreReceiverVariableByName(u16),
    /// `send selector arity`
    Send {
        /// Literal index of the selector symbol.
        selector: u16,
        /// Number of arguments.
        arity: u16,
    },
    /// `superSend selector arity`
    SuperSend {
        /// Literal index of the selector symbol.
        selector: u16,
        /// Number of arguments.
        arity: u16,
    },
    /// `sendSpecial n`
    SendSpecial(SpecialSelector),
    /// `jump d`
    Jump(u16),
    /// `jumpIfTrue d`
    JumpIfTrue(u16),
    /// `jumpIfFalse d`
    JumpIfFalse(u16),
    /// `jumpBackward d`
    JumpBackward(u16),
    /// `returnMethod`
    ReturnMethod,
    /// `returnBlock`
    ReturnBlock,
    /// `returnNonLocal`
    ReturnNonLocal,
    /// `createBlock block copied`
    CreateBlock {
        /// Literal index of the `CompiledBlock`.
        block: u16,
        /// Number of values popped into the closure (0 in M1b: every outer binding is
        /// reached through the outer-context chain).
        copied: u16,
    },
    /// `pop`
    Pop,
    /// `dup`
    Dup,
}

/// Why a byte sequence is not an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The byte is not an opcode.
    UnknownOpcode(u8),
    /// The operands run past the end of the code.
    Truncated,
    /// An `ext` prefix before an instruction it cannot extend, or a second high byte for a
    /// single-operand instruction.
    InvalidExtension,
    /// A `sendSpecial` index with no selector.
    UnknownSpecialSelector(u16),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::UnknownOpcode(byte) => write!(f, "unknown opcode {byte:#04x}"),
            DecodeError::Truncated => write!(f, "instruction runs past the end of the code"),
            DecodeError::InvalidExtension => write!(f, "invalid ext prefix"),
            DecodeError::UnknownSpecialSelector(i) => write!(f, "unknown special selector {i}"),
        }
    }
}

impl std::error::Error for DecodeError {}

impl Instruction {
    /// The opcode of the instruction.
    pub fn opcode(&self) -> Opcode {
        use Instruction as I;
        match self {
            I::PushReceiverVariable(_) => Opcode::PushReceiverVariable,
            I::PushTemporary(_) => Opcode::PushTemporary,
            I::PushOuterTemporary { .. } => Opcode::PushOuterTemporary,
            I::PushLiteral(_) => Opcode::PushLiteral,
            I::PushGlobal(_) => Opcode::PushGlobal,
            I::PushSelf => Opcode::PushSelf,
            I::PushNil => Opcode::PushNil,
            I::PushTrue => Opcode::PushTrue,
            I::PushFalse => Opcode::PushFalse,
            I::PushThisContext => Opcode::PushThisContext,
            I::StoreReceiverVariable(_) => Opcode::StoreReceiverVariable,
            I::StoreTemporary(_) => Opcode::StoreTemporary,
            I::StoreOuterTemporary { .. } => Opcode::StoreOuterTemporary,
            I::StoreGlobal(_) => Opcode::StoreGlobal,
            I::PopStoreReceiverVariable(_) => Opcode::PopStoreReceiverVariable,
            I::PopStoreTemporary(_) => Opcode::PopStoreTemporary,
            I::PopStoreOuterTemporary { .. } => Opcode::PopStoreOuterTemporary,
            I::PopStoreGlobal(_) => Opcode::PopStoreGlobal,
            I::PopBindTemporary(_) => Opcode::PopBindTemporary,
            I::PushReceiverVariableByName(_) => Opcode::PushReceiverVariableByName,
            I::StoreReceiverVariableByName(_) => Opcode::StoreReceiverVariableByName,
            I::PopStoreReceiverVariableByName(_) => Opcode::PopStoreReceiverVariableByName,
            I::Send { .. } => Opcode::Send,
            I::SuperSend { .. } => Opcode::SuperSend,
            I::SendSpecial(_) => Opcode::SendSpecial,
            I::Jump(_) => Opcode::Jump,
            I::JumpIfTrue(_) => Opcode::JumpIfTrue,
            I::JumpIfFalse(_) => Opcode::JumpIfFalse,
            I::JumpBackward(_) => Opcode::JumpBackward,
            I::ReturnMethod => Opcode::ReturnMethod,
            I::ReturnBlock => Opcode::ReturnBlock,
            I::ReturnNonLocal => Opcode::ReturnNonLocal,
            I::CreateBlock { .. } => Opcode::CreateBlock,
            I::Pop => Opcode::Pop,
            I::Dup => Opcode::Dup,
        }
    }

    /// The operands in instruction order (none, one or two).
    pub fn operands(&self) -> (Option<u16>, Option<u16>) {
        use Instruction as I;
        match *self {
            I::PushReceiverVariable(n)
            | I::PushTemporary(n)
            | I::PushLiteral(n)
            | I::PushGlobal(n)
            | I::StoreReceiverVariable(n)
            | I::StoreTemporary(n)
            | I::StoreGlobal(n)
            | I::PopStoreReceiverVariable(n)
            | I::PopStoreTemporary(n)
            | I::PopStoreGlobal(n)
            | I::PopBindTemporary(n)
            | I::PushReceiverVariableByName(n)
            | I::StoreReceiverVariableByName(n)
            | I::PopStoreReceiverVariableByName(n)
            | I::Jump(n)
            | I::JumpIfTrue(n)
            | I::JumpIfFalse(n)
            | I::JumpBackward(n) => (Some(n), None),
            I::SendSpecial(s) => (Some(s.index()), None),
            I::PushOuterTemporary { level, index }
            | I::StoreOuterTemporary { level, index }
            | I::PopStoreOuterTemporary { level, index } => (Some(level), Some(index)),
            I::Send { selector, arity } | I::SuperSend { selector, arity } => {
                (Some(selector), Some(arity))
            }
            I::CreateBlock { block, copied } => (Some(block), Some(copied)),
            I::PushSelf
            | I::PushNil
            | I::PushTrue
            | I::PushFalse
            | I::PushThisContext
            | I::ReturnMethod
            | I::ReturnBlock
            | I::ReturnNonLocal
            | I::Pop
            | I::Dup => (None, None),
        }
    }

    /// Whether the interpreter may suspend, be preempted or run a safepoint handshake here.
    pub fn is_safepoint(&self) -> bool {
        matches!(
            self,
            Instruction::Send { .. }
                | Instruction::SuperSend { .. }
                | Instruction::SendSpecial(_)
                | Instruction::JumpBackward(_)
        )
    }

    /// Whether control never falls through to the next instruction.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Instruction::Jump(_)
                | Instruction::JumpBackward(_)
                | Instruction::ReturnMethod
                | Instruction::ReturnBlock
                | Instruction::ReturnNonLocal
        )
    }

    /// The entry of an access to a receiver variable by name, `None` for every other instruction
    /// (see the module documentation).
    pub fn by_name(&self) -> Option<u16> {
        match *self {
            Instruction::PushReceiverVariableByName(entry)
            | Instruction::StoreReceiverVariableByName(entry)
            | Instruction::PopStoreReceiverVariableByName(entry) => Some(entry),
            _ => None,
        }
    }

    /// The instruction that an access by name stands for where its variable has the number `slot`;
    /// every other instruction as it is.
    pub fn at_slot(self, slot: u16) -> Instruction {
        match self {
            Instruction::PushReceiverVariableByName(_) => Instruction::PushReceiverVariable(slot),
            Instruction::StoreReceiverVariableByName(_) => Instruction::StoreReceiverVariable(slot),
            Instruction::PopStoreReceiverVariableByName(_) => {
                Instruction::PopStoreReceiverVariable(slot)
            }
            other => other,
        }
    }

    /// Whether the instruction is a jump of any kind.
    pub fn is_jump(&self) -> bool {
        matches!(
            self,
            Instruction::Jump(_)
                | Instruction::JumpIfTrue(_)
                | Instruction::JumpIfFalse(_)
                | Instruction::JumpBackward(_)
        )
    }

    /// Whether the instruction is a return.
    pub fn is_return(&self) -> bool {
        matches!(
            self,
            Instruction::ReturnMethod | Instruction::ReturnBlock | Instruction::ReturnNonLocal
        )
    }

    /// `(pops, pushes)`: the values the instruction requires on the stack and the values
    /// it leaves. `dup` is `(1, 2)`, a store `(1, 1)`.
    pub fn stack_effect(&self) -> (u16, u16) {
        use Instruction as I;
        match *self {
            I::PushReceiverVariable(_)
            | I::PushTemporary(_)
            | I::PushOuterTemporary { .. }
            | I::PushLiteral(_)
            | I::PushGlobal(_)
            | I::PushSelf
            | I::PushNil
            | I::PushTrue
            | I::PushFalse
            | I::PushReceiverVariableByName(_)
            | I::PushThisContext => (0, 1),
            I::StoreReceiverVariable(_)
            | I::StoreReceiverVariableByName(_)
            | I::StoreTemporary(_)
            | I::StoreOuterTemporary { .. }
            | I::StoreGlobal(_) => (1, 1),
            I::PopStoreReceiverVariable(_)
            | I::PopStoreReceiverVariableByName(_)
            | I::PopStoreTemporary(_)
            | I::PopStoreOuterTemporary { .. }
            | I::PopStoreGlobal(_)
            | I::PopBindTemporary(_)
            | I::Pop
            | I::JumpIfTrue(_)
            | I::JumpIfFalse(_)
            | I::ReturnMethod
            | I::ReturnBlock
            | I::ReturnNonLocal => (1, 0),
            I::Send { arity, .. } | I::SuperSend { arity, .. } => (arity + 1, 1),
            I::SendSpecial(s) => (s.arity() + 1, 1),
            I::Jump(_) | I::JumpBackward(_) => (0, 0),
            I::CreateBlock { copied, .. } => (copied, 1),
            I::Dup => (1, 2),
        }
    }

    /// The jump target for an instruction ending at `next_pc`, if it is a jump.
    pub fn jump_target(&self, next_pc: usize) -> Option<usize> {
        match *self {
            Instruction::Jump(d) | Instruction::JumpIfTrue(d) | Instruction::JumpIfFalse(d) => {
                Some(next_pc + usize::from(d))
            }
            Instruction::JumpBackward(d) => next_pc.checked_sub(usize::from(d)),
            _ => None,
        }
    }

    /// Appends the encoding to `out`.
    pub fn encode(&self, out: &mut Vec<u8>) {
        let opcode = self.opcode();
        let (a, b) = self.operands();
        match opcode.operand_layout() {
            OperandLayout::None => out.push(opcode as u8),
            OperandLayout::Jump => {
                out.push(opcode as u8);
                out.extend_from_slice(&a.unwrap_or(0).to_le_bytes());
            }
            OperandLayout::Byte | OperandLayout::TwoBytes => {
                let a = a.unwrap_or(0);
                let b = b.unwrap_or(0);
                if a > 0xFF || b > 0xFF {
                    out.push(Opcode::Ext as u8);
                    out.push((a >> 8) as u8);
                    out.push((b >> 8) as u8);
                }
                out.push(opcode as u8);
                out.push(a as u8);
                if opcode.operand_layout() == OperandLayout::TwoBytes {
                    out.push(b as u8);
                }
            }
        }
    }

    /// The encoding as a new vector.
    pub fn encoded(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(6);
        self.encode(&mut out);
        out
    }

    /// Decodes the instruction at `pc`, returning it with the pc of the next instruction.
    pub fn decode(code: &[u8], pc: usize) -> Result<(Instruction, usize), DecodeError> {
        let byte = *code.get(pc).ok_or(DecodeError::Truncated)?;
        let mut opcode = Opcode::from_byte(byte).ok_or(DecodeError::UnknownOpcode(byte))?;
        let mut pos = pc + 1;
        let (mut hi_a, mut hi_b) = (0u16, 0u16);
        if opcode == Opcode::Ext {
            hi_a = u16::from(*code.get(pos).ok_or(DecodeError::Truncated)?);
            hi_b = u16::from(*code.get(pos + 1).ok_or(DecodeError::Truncated)?);
            pos += 2;
            let byte = *code.get(pos).ok_or(DecodeError::Truncated)?;
            opcode = Opcode::from_byte(byte).ok_or(DecodeError::UnknownOpcode(byte))?;
            pos += 1;
            match opcode.operand_layout() {
                OperandLayout::Byte if hi_b == 0 => {}
                OperandLayout::TwoBytes if opcode != Opcode::Ext => {}
                _ => return Err(DecodeError::InvalidExtension),
            }
        }
        let mut byte_operand = |hi: u16| -> Result<u16, DecodeError> {
            let lo = *code.get(pos).ok_or(DecodeError::Truncated)?;
            pos += 1;
            Ok((hi << 8) | u16::from(lo))
        };
        let (a, b) = match opcode.operand_layout() {
            OperandLayout::None => (0, 0),
            OperandLayout::Byte => (byte_operand(hi_a)?, 0),
            OperandLayout::TwoBytes => {
                let a = byte_operand(hi_a)?;
                (a, byte_operand(hi_b)?)
            }
            OperandLayout::Jump => {
                let lo = *code.get(pos).ok_or(DecodeError::Truncated)?;
                let hi = *code.get(pos + 1).ok_or(DecodeError::Truncated)?;
                pos += 2;
                (u16::from_le_bytes([lo, hi]), 0)
            }
        };
        use Instruction as I;
        let instruction = match opcode {
            Opcode::PushReceiverVariable => I::PushReceiverVariable(a),
            Opcode::PushTemporary => I::PushTemporary(a),
            Opcode::PushOuterTemporary => I::PushOuterTemporary { level: a, index: b },
            Opcode::PushLiteral => I::PushLiteral(a),
            Opcode::PushGlobal => I::PushGlobal(a),
            Opcode::PushSelf => I::PushSelf,
            Opcode::PushNil => I::PushNil,
            Opcode::PushTrue => I::PushTrue,
            Opcode::PushFalse => I::PushFalse,
            Opcode::PushThisContext => I::PushThisContext,
            Opcode::StoreReceiverVariable => I::StoreReceiverVariable(a),
            Opcode::StoreTemporary => I::StoreTemporary(a),
            Opcode::StoreOuterTemporary => I::StoreOuterTemporary { level: a, index: b },
            Opcode::StoreGlobal => I::StoreGlobal(a),
            Opcode::PopStoreReceiverVariable => I::PopStoreReceiverVariable(a),
            Opcode::PopStoreTemporary => I::PopStoreTemporary(a),
            Opcode::PopStoreOuterTemporary => I::PopStoreOuterTemporary { level: a, index: b },
            Opcode::PopStoreGlobal => I::PopStoreGlobal(a),
            Opcode::PopBindTemporary => I::PopBindTemporary(a),
            Opcode::PushReceiverVariableByName => I::PushReceiverVariableByName(a),
            Opcode::StoreReceiverVariableByName => I::StoreReceiverVariableByName(a),
            Opcode::PopStoreReceiverVariableByName => I::PopStoreReceiverVariableByName(a),
            Opcode::Send => I::Send {
                selector: a,
                arity: b,
            },
            Opcode::SuperSend => I::SuperSend {
                selector: a,
                arity: b,
            },
            Opcode::SendSpecial => I::SendSpecial(
                SpecialSelector::from_index(a).ok_or(DecodeError::UnknownSpecialSelector(a))?,
            ),
            Opcode::Jump => I::Jump(a),
            Opcode::JumpIfTrue => I::JumpIfTrue(a),
            Opcode::JumpIfFalse => I::JumpIfFalse(a),
            Opcode::JumpBackward => I::JumpBackward(a),
            Opcode::ReturnMethod => I::ReturnMethod,
            Opcode::ReturnBlock => I::ReturnBlock,
            Opcode::ReturnNonLocal => I::ReturnNonLocal,
            Opcode::CreateBlock => I::CreateBlock {
                block: a,
                copied: b,
            },
            Opcode::Pop => I::Pop,
            Opcode::Dup => I::Dup,
            Opcode::Ext => return Err(DecodeError::InvalidExtension),
        };
        Ok((instruction, pos))
    }

    /// [`Instruction::decode`] for the interpreter's step (slice WS-T0; ADR-036 question 7 (b)):
    /// one `match` on the opcode byte, each arm reading its own operands with one bounds check —
    /// none of them a search for the opcode, a match over the operand layout, or a second match to
    /// build the instruction —, inlined into its caller. An `ext` prefix, which the compiler emits
    /// only past 255 temporaries, literals or arguments, and everything `decode` refuses go to
    /// `decode` out of line, so the answer is always `decode`'s (a test compares the two over
    /// every sequence of up to three bytes, the third from a sample, and every `ext` form over a
    /// sample).
    #[inline(always)]
    pub fn decode_inline(code: &[u8], pc: usize) -> Result<(Instruction, usize), DecodeError> {
        use Instruction as I;
        let Some(&opcode) = code.get(pc) else {
            return Instruction::decode_out_of_line(code, pc);
        };
        match opcode {
            byte::PUSH_RECEIVER_VARIABLE => Self::one_byte(code, pc, I::PushReceiverVariable),
            byte::PUSH_TEMPORARY => Self::one_byte(code, pc, I::PushTemporary),
            byte::PUSH_OUTER_TEMPORARY => Self::two_bytes(code, pc, |level, index| {
                I::PushOuterTemporary { level, index }
            }),
            byte::PUSH_LITERAL => Self::one_byte(code, pc, I::PushLiteral),
            byte::PUSH_GLOBAL => Self::one_byte(code, pc, I::PushGlobal),
            byte::PUSH_SELF => Ok((I::PushSelf, pc + 1)),
            byte::PUSH_NIL => Ok((I::PushNil, pc + 1)),
            byte::PUSH_TRUE => Ok((I::PushTrue, pc + 1)),
            byte::PUSH_FALSE => Ok((I::PushFalse, pc + 1)),
            byte::PUSH_THIS_CONTEXT => Ok((I::PushThisContext, pc + 1)),
            byte::STORE_RECEIVER_VARIABLE => Self::one_byte(code, pc, I::StoreReceiverVariable),
            byte::STORE_TEMPORARY => Self::one_byte(code, pc, I::StoreTemporary),
            byte::STORE_OUTER_TEMPORARY => Self::two_bytes(code, pc, |level, index| {
                I::StoreOuterTemporary { level, index }
            }),
            byte::STORE_GLOBAL => Self::one_byte(code, pc, I::StoreGlobal),
            byte::POP_STORE_RECEIVER_VARIABLE => {
                Self::one_byte(code, pc, I::PopStoreReceiverVariable)
            }
            byte::POP_STORE_TEMPORARY => Self::one_byte(code, pc, I::PopStoreTemporary),
            byte::POP_STORE_OUTER_TEMPORARY => Self::two_bytes(code, pc, |level, index| {
                I::PopStoreOuterTemporary { level, index }
            }),
            byte::POP_STORE_GLOBAL => Self::one_byte(code, pc, I::PopStoreGlobal),
            byte::POP_BIND_TEMPORARY => Self::one_byte(code, pc, I::PopBindTemporary),
            byte::SEND => Self::two_bytes(code, pc, |selector, arity| I::Send { selector, arity }),
            byte::SUPER_SEND => {
                Self::two_bytes(code, pc, |selector, arity| I::SuperSend { selector, arity })
            }
            byte::SEND_SPECIAL => match code
                .get(pc + 1)
                .and_then(|&n| SpecialSelector::from_index(u16::from(n)))
            {
                Some(selector) => Ok((I::SendSpecial(selector), pc + 2)),
                None => Instruction::decode_out_of_line(code, pc),
            },
            byte::JUMP => Self::jump_distance(code, pc, I::Jump),
            byte::JUMP_IF_TRUE => Self::jump_distance(code, pc, I::JumpIfTrue),
            byte::JUMP_IF_FALSE => Self::jump_distance(code, pc, I::JumpIfFalse),
            byte::JUMP_BACKWARD => Self::jump_distance(code, pc, I::JumpBackward),
            byte::RETURN_METHOD => Ok((I::ReturnMethod, pc + 1)),
            byte::RETURN_BLOCK => Ok((I::ReturnBlock, pc + 1)),
            byte::RETURN_NON_LOCAL => Ok((I::ReturnNonLocal, pc + 1)),
            byte::CREATE_BLOCK => {
                Self::two_bytes(code, pc, |block, copied| I::CreateBlock { block, copied })
            }
            byte::POP => Ok((I::Pop, pc + 1)),
            byte::DUP => Ok((I::Dup, pc + 1)),
            // `ext`, the accesses by name, and a byte that is no opcode.
            _ => Instruction::decode_out_of_line(code, pc),
        }
    }

    /// [`Instruction::decode_inline`]'s instruction of one operand byte, two bytes long.
    #[inline(always)]
    fn one_byte(
        code: &[u8],
        pc: usize,
        make: impl FnOnce(u16) -> Instruction,
    ) -> Result<(Instruction, usize), DecodeError> {
        match code.get(pc + 1) {
            Some(&a) => Ok((make(u16::from(a)), pc + 2)),
            None => Instruction::decode_out_of_line(code, pc),
        }
    }

    /// [`Instruction::decode_inline`]'s instruction of two operand bytes, three bytes long.
    #[inline(always)]
    fn two_bytes(
        code: &[u8],
        pc: usize,
        make: impl FnOnce(u16, u16) -> Instruction,
    ) -> Result<(Instruction, usize), DecodeError> {
        match code.get(pc + 1..pc + 3) {
            Some(&[a, b]) => Ok((make(u16::from(a), u16::from(b)), pc + 3)),
            _ => Instruction::decode_out_of_line(code, pc),
        }
    }

    /// [`Instruction::decode_inline`]'s jump, its little-endian distance, three bytes long.
    #[inline(always)]
    fn jump_distance(
        code: &[u8],
        pc: usize,
        make: impl FnOnce(u16) -> Instruction,
    ) -> Result<(Instruction, usize), DecodeError> {
        match code.get(pc + 1..pc + 3) {
            Some(&[lo, hi]) => Ok((make(u16::from_le_bytes([lo, hi])), pc + 3)),
            _ => Instruction::decode_out_of_line(code, pc),
        }
    }

    /// [`Instruction::decode`], out of line and cold: [`Instruction::decode_inline`]'s rare arms.
    #[cold]
    #[inline(never)]
    fn decode_out_of_line(code: &[u8], pc: usize) -> Result<(Instruction, usize), DecodeError> {
        Instruction::decode(code, pc)
    }

    /// Decodes a whole code vector into `(pc, instruction)` pairs.
    pub fn decode_all(code: &[u8]) -> Result<Vec<(usize, Instruction)>, (usize, DecodeError)> {
        let mut out = Vec::new();
        let mut pc = 0;
        while pc < code.len() {
            let (instruction, next) = Instruction::decode(code, pc).map_err(|e| (pc, e))?;
            out.push((pc, instruction));
            pc = next;
        }
        Ok(out)
    }
}

impl fmt::Display for Instruction {
    /// The mnemonic followed by the operands, as the disassembler prints it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.opcode().mnemonic())?;
        match self.operands() {
            (Some(a), Some(b)) => write!(f, " {a} {b}"),
            (Some(a), None) => write!(f, " {a}"),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_instructions() -> Vec<Instruction> {
        use Instruction as I;
        vec![
            I::PushReceiverVariable(3),
            I::PushTemporary(0),
            I::PushOuterTemporary { level: 2, index: 5 },
            I::PushLiteral(7),
            I::PushGlobal(8),
            I::PushSelf,
            I::PushNil,
            I::PushTrue,
            I::PushFalse,
            I::PushThisContext,
            I::StoreReceiverVariable(1),
            I::StoreTemporary(2),
            I::StoreOuterTemporary { level: 1, index: 0 },
            I::StoreGlobal(3),
            I::PopStoreReceiverVariable(4),
            I::PopStoreTemporary(5),
            I::PopStoreOuterTemporary { level: 3, index: 1 },
            I::PopStoreGlobal(6),
            I::PopBindTemporary(7),
            I::PushReceiverVariableByName(2),
            I::StoreReceiverVariableByName(0),
            I::PopStoreReceiverVariableByName(255),
            I::Send {
                selector: 9,
                arity: 2,
            },
            I::SuperSend {
                selector: 10,
                arity: 0,
            },
            I::SendSpecial(SpecialSelector::Plus),
            I::Jump(300),
            I::JumpIfTrue(1),
            I::JumpIfFalse(65535),
            I::JumpBackward(12),
            I::ReturnMethod,
            I::ReturnBlock,
            I::ReturnNonLocal,
            I::CreateBlock {
                block: 11,
                copied: 0,
            },
            I::Pop,
            I::Dup,
        ]
    }

    #[test]
    fn every_instruction_round_trips() {
        for instruction in all_instructions() {
            let bytes = instruction.encoded();
            let (decoded, next) = Instruction::decode(&bytes, 0).unwrap();
            assert_eq!(decoded, instruction);
            assert_eq!(next, bytes.len());
            assert_ne!(
                bytes[0],
                Opcode::Ext as u8,
                "{instruction:?} needs no prefix"
            );
            let layout = instruction.opcode().operand_layout();
            let expected_len = match layout {
                OperandLayout::None => 1,
                OperandLayout::Byte => 2,
                OperandLayout::TwoBytes => 3,
                OperandLayout::Jump => 3,
            };
            assert_eq!(bytes.len(), expected_len, "{instruction:?}");
        }
        // The whole sequence decodes as a unit.
        let mut code = Vec::new();
        for instruction in all_instructions() {
            instruction.encode(&mut code);
        }
        let decoded = Instruction::decode_all(&code).unwrap();
        assert_eq!(
            decoded.iter().map(|(_, i)| *i).collect::<Vec<_>>(),
            all_instructions()
        );
        assert_eq!(decoded[0].0, 0);
        assert_eq!(decoded[1].0, 2);
    }

    #[test]
    fn large_operands_use_the_extension_prefix() {
        let push = Instruction::PushLiteral(0x1234);
        assert_eq!(push.encoded(), [0xF0, 0x12, 0x00, 0x03, 0x34]);
        assert_eq!(Instruction::decode(&push.encoded(), 0).unwrap(), (push, 5));
        let send = Instruction::Send {
            selector: 0x0102,
            arity: 0x0304,
        };
        assert_eq!(send.encoded(), [0xF0, 0x01, 0x03, 0x20, 0x02, 0x04]);
        assert_eq!(Instruction::decode(&send.encoded(), 0).unwrap(), (send, 6));
        let outer = Instruction::PushOuterTemporary {
            level: 1,
            index: 256,
        };
        assert_eq!(outer.encoded(), [0xF0, 0x00, 0x01, 0x02, 0x01, 0x00]);
        assert_eq!(
            Instruction::decode(&outer.encoded(), 0).unwrap(),
            (outer, 6)
        );
        // Jumps are u16 little-endian without a prefix.
        assert_eq!(Instruction::Jump(0x0102).encoded(), [0x30, 0x02, 0x01]);
    }

    #[test]
    fn decoding_rejects_malformed_bytes() {
        assert_eq!(
            Instruction::decode(&[0x77], 0),
            Err(DecodeError::UnknownOpcode(0x77))
        );
        assert_eq!(Instruction::decode(&[], 0), Err(DecodeError::Truncated));
        assert_eq!(Instruction::decode(&[0x01], 0), Err(DecodeError::Truncated));
        assert_eq!(
            Instruction::decode(&[0x02, 1], 0),
            Err(DecodeError::Truncated)
        );
        assert_eq!(
            Instruction::decode(&[0x30, 1], 0),
            Err(DecodeError::Truncated)
        );
        assert_eq!(Instruction::decode(&[0xF0], 0), Err(DecodeError::Truncated));
        assert_eq!(
            Instruction::decode(&[0xF0, 0, 0], 0),
            Err(DecodeError::Truncated)
        );
        assert_eq!(
            Instruction::decode(&[0xF0, 0, 0, 0x01], 0),
            Err(DecodeError::Truncated)
        );
        // ext before a jump, a no-operand instruction, another ext, or with a second high
        // byte for a single-operand instruction.
        assert_eq!(
            Instruction::decode(&[0xF0, 0, 0, 0x30, 0, 0], 0),
            Err(DecodeError::InvalidExtension)
        );
        assert_eq!(
            Instruction::decode(&[0xF0, 0, 0, 0x05], 0),
            Err(DecodeError::InvalidExtension)
        );
        assert_eq!(
            Instruction::decode(&[0xF0, 0, 0, 0xF0, 0, 0, 0x01, 0], 0),
            Err(DecodeError::InvalidExtension)
        );
        assert_eq!(
            Instruction::decode(&[0xF0, 0, 1, 0x01, 0], 0),
            Err(DecodeError::InvalidExtension)
        );
        assert_eq!(
            Instruction::decode(&[0x22, 99], 0),
            Err(DecodeError::UnknownSpecialSelector(99))
        );
        assert_eq!(
            Instruction::decode_all(&[0x05, 0x77]),
            Err((1, DecodeError::UnknownOpcode(0x77)))
        );
        assert_eq!(
            DecodeError::UnknownOpcode(0x77).to_string(),
            "unknown opcode 0x77"
        );
        assert!(DecodeError::Truncated.to_string().contains("past the end"));
        assert!(DecodeError::InvalidExtension.to_string().contains("ext"));
        assert!(
            DecodeError::UnknownSpecialSelector(3)
                .to_string()
                .contains("special selector 3")
        );
    }

    /// Slice WS-T0: the table answers what the search of `Opcode::ALL` it replaced answered, for
    /// every byte.
    #[test]
    fn from_byte_answers_the_search_for_every_byte() {
        for byte in 0..=u8::MAX {
            let searched = Opcode::ALL.iter().copied().find(|op| *op as u8 == byte);
            assert_eq!(Opcode::from_byte(byte), searched, "byte {byte:#04x}");
        }
    }

    /// Slice WS-T0: `decode_inline` answers `decode`'s instruction, next `pc` or error for every
    /// sequence of up to three bytes whose third is one of a sample, for every `ext`-prefixed
    /// sequence of up to six bytes over a sample, at `pc` 0 and after a leading byte, and past the
    /// end.
    #[test]
    fn decode_inline_answers_decode() {
        const SAMPLE: [u8; 11] = [0, 1, 2, 13, 14, 0x22, 0x30, 0x7F, 0x80, 0xF0, 0xFF];
        let same = |code: &[u8], pc: usize| {
            assert_eq!(
                Instruction::decode_inline(code, pc),
                Instruction::decode(code, pc),
                "{code:02x?} at {pc}"
            );
        };
        let mut code = Vec::with_capacity(8);
        for b0 in 0..=u8::MAX {
            for b1 in 0..=u8::MAX {
                for b2 in SAMPLE {
                    let all = [0x05, b0, b1, b2];
                    for len in 1..=all.len() {
                        same(&all[1..len], 0);
                        same(&all[..len], 1);
                    }
                }
            }
        }
        for hi_a in [0, 1, 0xFF] {
            for hi_b in [0, 1, 0xFF] {
                for op in 0..=u8::MAX {
                    for lo_a in SAMPLE {
                        for lo_b in SAMPLE {
                            code.clear();
                            code.extend_from_slice(&[0xF0, hi_a, hi_b, op, lo_a, lo_b]);
                            for len in 0..=code.len() {
                                same(&code[..len], 0);
                            }
                        }
                    }
                }
            }
        }
        for instruction in all_instructions() {
            let bytes = instruction.encoded();
            same(&bytes, 0);
            assert_eq!(
                Instruction::decode_inline(&bytes, 0),
                Ok((instruction, bytes.len()))
            );
        }
        same(&[], 0);
        same(&[0x05, 0x06], 2);
        same(&[0x05, 0x06], 7);
    }

    #[test]
    fn opcode_table_is_consistent() {
        for opcode in Opcode::ALL {
            assert_eq!(Opcode::from_byte(opcode as u8), Some(opcode));
            assert!(!opcode.mnemonic().is_empty());
        }
        assert_eq!(Opcode::from_byte(0xFF), None);
        let mut bytes: Vec<u8> = Opcode::ALL.iter().map(|op| *op as u8).collect();
        bytes.sort_unstable();
        bytes.dedup();
        assert_eq!(bytes.len(), Opcode::ALL.len(), "opcode bytes are unique");
        assert_eq!(Opcode::Ext.operand_layout(), OperandLayout::TwoBytes);
    }

    #[test]
    fn special_selectors_round_trip() {
        for (i, selector) in SpecialSelector::ALL.iter().enumerate() {
            assert_eq!(selector.index(), i as u16);
            assert_eq!(SpecialSelector::from_index(i as u16), Some(*selector));
            assert_eq!(
                SpecialSelector::from_selector(selector.selector()),
                Some(*selector)
            );
            assert_eq!(selector.arity(), 1);
        }
        assert_eq!(SpecialSelector::from_selector("foo"), None);
        assert_eq!(SpecialSelector::from_index(14), None);
        assert_eq!(SpecialSelector::Modulo.selector(), "\\\\");
    }

    #[test]
    fn safepoints_effects_and_targets() {
        use Instruction as I;
        let send = I::Send {
            selector: 0,
            arity: 2,
        };
        assert!(send.is_safepoint());
        assert!(
            I::SuperSend {
                selector: 0,
                arity: 0
            }
            .is_safepoint()
        );
        assert!(I::SendSpecial(SpecialSelector::Less).is_safepoint());
        assert!(I::JumpBackward(3).is_safepoint());
        assert!(!I::Jump(3).is_safepoint());
        assert!(!I::PushSelf.is_safepoint());
        assert_eq!(send.stack_effect(), (3, 1));
        assert_eq!(I::SendSpecial(SpecialSelector::Plus).stack_effect(), (2, 1));
        assert_eq!(I::Dup.stack_effect(), (1, 2));
        assert_eq!(I::StoreTemporary(0).stack_effect(), (1, 1));
        assert_eq!(I::PopBindTemporary(0).stack_effect(), (1, 0));
        assert_eq!(
            I::CreateBlock {
                block: 0,
                copied: 2
            }
            .stack_effect(),
            (2, 1)
        );
        assert_eq!(I::ReturnMethod.stack_effect(), (1, 0));
        assert_eq!(I::Jump(1).stack_effect(), (0, 0));
        assert!(I::Jump(0).is_terminal() && I::ReturnBlock.is_terminal());
        assert!(!I::JumpIfTrue(0).is_terminal());
        assert!(I::ReturnNonLocal.is_return() && !I::Pop.is_return());
        assert!(I::JumpIfTrue(0).is_jump() && I::JumpBackward(0).is_jump());
        assert!(!I::Pop.is_jump());
        assert_eq!(I::Jump(5).jump_target(10), Some(15));
        assert_eq!(I::JumpIfFalse(0).jump_target(10), Some(10));
        assert_eq!(I::JumpBackward(10).jump_target(10), Some(0));
        assert_eq!(I::JumpBackward(11).jump_target(10), None);
        assert_eq!(I::Pop.jump_target(10), None);
        assert_eq!(send.to_string(), "send 0 2");
        assert_eq!(I::PushSelf.to_string(), "pushSelf");
        assert_eq!(I::PushLiteral(4).to_string(), "pushLiteral 4");
        assert_eq!(
            I::PushOuterTemporary { level: 1, index: 2 }.to_string(),
            "pushOuterTemporary 1 2"
        );
        assert_eq!(
            I::SendSpecial(SpecialSelector::Equal).to_string(),
            "sendSpecial 10"
        );
    }
}
