//! The bytecode verifier (ADR-005), run by the compiler on every result, by the image
//! builder before lowering and by the runtime before installing a method.
//!
//! Checked properties:
//!
//! - **Headers**: `temps.len() == num_temps`, the first `num_args` slots are arguments and
//!   no later slot is; a block's `home_depth` equals its lexical depth and its home
//!   descriptor agrees with the method and with `contains_lexical_nlr`.
//! - **Decoding**: every byte belongs to an instruction; `ext` prefixes are well formed.
//! - **Operands**: literal indices are in range and of the right kind (a symbol for sends,
//!   a binding for the global instructions, a block for `createBlock`, neither for
//!   `pushLiteral`); temporary indices are below `num_temps`; outer accesses name an
//!   existing enclosing scope and slot; receiver-variable indices are below the instance
//!   size when the caller knows it.
//! - **Counts**: a send, to `super` too, has the arguments that its selector takes
//!   ([`selector_arity`]); `createBlock` copies no value.
//! - **Control flow**: jump targets are instruction boundaries inside the code; no
//!   reachable path falls off the end; `returnMethod` only in method code,
//!   `returnBlock`/`returnNonLocal` only in block code.
//! - **Stack**: on every reachable path the depth never goes negative or above
//!   `max_stack`, and every join point is reached with one depth.
//! - **Immutable bindings** (ADR-004): no store into an argument or binding slot, own or
//!   outer; `popBindTemporary` targets only binding slots.
//! - **Manifests** (§6.8.3): a block's manifest lists exactly the outer bindings and the
//!   `self` reference used by its code and by nested blocks, each with the kind implied by
//!   the slot (arguments and bindings are immutable bindings, temporaries are mutable
//!   cells) and the right name; nothing unused is listed.
//! - **Non-local returns**: `contains_lexical_nlr` is true exactly when a `returnNonLocal`
//!   occurs in the block or a nested block.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::model::{
    CaptureEntry, CaptureKind, CompiledBlock, CompiledMethod, Literal, TempDecl, TempKind,
    selector_arity,
};
use crate::opcode::Instruction;

/// What the verifier knows about the receiver, beyond the method itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VerifyOptions {
    /// The receiver's number of named instance variables, when known; receiver-variable
    /// indices are checked against it.
    pub instance_variables: Option<u16>,
}

/// The rule a method violates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerifyErrorKind {
    /// Inconsistent header fields.
    Header,
    /// Bytes that are not an instruction.
    Decode,
    /// A literal index out of range.
    LiteralIndex,
    /// A literal of the wrong kind for the instruction.
    LiteralKind,
    /// A count that is not that of what the instruction names: the arguments of a send, the
    /// copied values of a block.
    Count,
    /// A temporary index out of range.
    TemporaryIndex,
    /// A receiver-variable index out of range.
    ReceiverVariableIndex,
    /// An access to a receiver variable by name, which only a session's renumbered code has.
    SessionOnly,
    /// An outer access naming no enclosing scope or slot.
    OuterScope,
    /// A jump to something that is not an instruction boundary.
    JumpTarget,
    /// A pop from an empty stack.
    StackUnderflow,
    /// A push above `max_stack`.
    StackOverflow,
    /// A join point reached with different depths.
    InconsistentStackDepth,
    /// A reachable path reaching the end of the code.
    FallsOffEnd,
    /// A store into an argument or binding slot.
    ImmutableStore,
    /// A `popBindTemporary` into a slot that is not a binding.
    InvalidBind,
    /// A return instruction of the wrong kind for method or block code.
    InvalidReturn,
    /// `contains_lexical_nlr` disagreeing with the code.
    NonLocalReturnFlag,
    /// A manifest that misses, adds or misclassifies a dependency.
    Manifest,
}

/// A verification failure with its location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyError {
    /// The rule violated.
    pub kind: VerifyErrorKind,
    /// The instruction's pc within the code unit, when the error concerns one.
    pub pc: Option<usize>,
    /// Literal indices leading from the method to the block the error is in (empty for the
    /// method's own code).
    pub block_path: Vec<u16>,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.kind)?;
        if !self.block_path.is_empty() {
            let path: Vec<String> = self.block_path.iter().map(u16::to_string).collect();
            write!(f, " in block {}", path.join("/"))?;
        }
        if let Some(pc) = self.pc {
            write!(f, " at pc {pc}")?;
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for VerifyError {}

/// Verifies a method and every block it contains.
pub fn verify_method(method: &CompiledMethod) -> Result<(), VerifyError> {
    verify_method_with(method, VerifyOptions::default())
}

/// Verifies a method with knowledge about the receiver.
pub fn verify_method_with(
    method: &CompiledMethod,
    options: VerifyOptions,
) -> Result<(), VerifyError> {
    let unit = Unit {
        temps: &method.temps,
        literals: &method.literals,
        bytecodes: &method.bytecodes,
        num_args: method.num_args,
        num_temps: method.num_temps,
        max_stack: method.max_stack,
        block: None,
    };
    let mut verifier = Verifier {
        method,
        options,
        path: Vec::new(),
    };
    verifier.verify(unit)
}

/// The parts of a method or a block that the rules read alike.
struct Unit<'a> {
    temps: &'a [TempDecl],
    literals: &'a [Literal],
    bytecodes: &'a [u8],
    num_args: u16,
    num_temps: u16,
    max_stack: u16,
    block: Option<&'a CompiledBlock>,
}

impl<'a> Unit<'a> {
    fn of_block(block: &'a CompiledBlock) -> Self {
        Self {
            temps: &block.temps,
            literals: &block.literals,
            bytecodes: &block.bytecodes,
            num_args: block.num_args,
            num_temps: block.num_temps,
            max_stack: block.max_stack,
            block: Some(block),
        }
    }
}

/// A unit whose own code is verified and whose nested blocks are being verified.
struct Open<'a> {
    unit: Unit<'a>,
    deps: Dependencies,
    nested_nlr: bool,
    /// The literals not looked at yet begin here.
    next: usize,
}

/// What a code unit needs from enclosing scopes.
#[derive(Default)]
struct Dependencies {
    /// `(level, index)` relative to the unit → kind of the slot.
    outer: BTreeMap<(u16, u16), CaptureKind>,
    references_self: bool,
    has_non_local_return: bool,
}

struct Verifier<'a> {
    method: &'a CompiledMethod,
    options: VerifyOptions,
    path: Vec<u16>,
}

impl Verifier<'_> {
    fn error(
        &self,
        kind: VerifyErrorKind,
        pc: Option<usize>,
        message: impl Into<String>,
    ) -> VerifyError {
        VerifyError {
            kind,
            pc,
            block_path: self.path.clone(),
            message: message.into(),
        }
    }

    fn fail<T>(
        &self,
        kind: VerifyErrorKind,
        pc: Option<usize>,
        message: impl Into<String>,
    ) -> Result<T, VerifyError> {
        Err(self.error(kind, pc, message))
    }

    /// Verifies `method` and its nested blocks, depth first, the dependencies propagated outward
    /// (§6.8.3). A block nested in a block takes a turn of this loop, not a native frame.
    fn verify<'a>(&mut self, method: Unit<'a>) -> Result<(), VerifyError> {
        // The temporaries of the units around the innermost open one, outermost first.
        let mut enclosing: Vec<&'a [TempDecl]> = Vec::new();
        let mut open = vec![self.open_unit(method, &enclosing)?];
        while let Some(innermost) = open.last_mut() {
            let literals = innermost.unit.literals;
            let nested = literals[innermost.next..]
                .iter()
                .position(|literal| matches!(literal, Literal::Block(_)))
                .map(|after| innermost.next + after);
            if let Some(index) = nested
                && let Literal::Block(block) = &literals[index]
            {
                innermost.next = index + 1;
                self.path.push(index as u16);
                enclosing.push(innermost.unit.temps);
                open.push(self.open_unit(Unit::of_block(block), &enclosing)?);
                continue;
            }
            let Some(verified) = open.pop() else { break };
            let has_nlr = verified.unit.block.is_some_and(|b| b.contains_lexical_nlr);
            let deps = self.close_unit(verified, &enclosing)?;
            if let Some(outer) = open.last_mut() {
                enclosing.pop();
                self.path.pop();
                for ((level, slot), kind) in deps.outer {
                    if level >= 2 {
                        outer.deps.outer.insert((level - 1, slot), kind);
                    }
                }
                outer.deps.references_self |= deps.references_self;
                outer.nested_nlr |= has_nlr;
            }
        }
        Ok(())
    }

    /// Verifies the unit's own code; `enclosing` lists the temporaries of the method and of every
    /// enclosing block, outermost first.
    fn open_unit<'a>(
        &self,
        unit: Unit<'a>,
        enclosing: &[&[TempDecl]],
    ) -> Result<Open<'a>, VerifyError> {
        self.check_header(&unit, enclosing.len())?;
        let instructions = self.decode(&unit)?;
        let boundaries: BTreeSet<usize> = instructions.iter().map(|(pc, _, _)| *pc).collect();
        let mut deps = Dependencies::default();
        for (pc, instruction, next_pc) in &instructions {
            self.check_operands(&unit, enclosing, *pc, *instruction, &mut deps)?;
            if instruction.is_jump() {
                match instruction.jump_target(*next_pc) {
                    Some(target) if boundaries.contains(&target) => {}
                    Some(target) => {
                        return self.fail(
                            VerifyErrorKind::JumpTarget,
                            Some(*pc),
                            format!("{instruction} targets {target}, which is not an instruction"),
                        );
                    }
                    None => {
                        return self.fail(
                            VerifyErrorKind::JumpTarget,
                            Some(*pc),
                            format!("{instruction} targets a position before the code"),
                        );
                    }
                }
            }
        }
        self.check_stack(&unit, &instructions)?;
        Ok(Open {
            unit,
            deps,
            nested_nlr: false,
            next: 0,
        })
    }

    /// Checks what a unit says about its captures and returns, once its nested blocks are
    /// verified, and answers its dependencies.
    fn close_unit(
        &self,
        verified: Open<'_>,
        enclosing: &[&[TempDecl]],
    ) -> Result<Dependencies, VerifyError> {
        let Open {
            unit,
            mut deps,
            nested_nlr,
            ..
        } = verified;
        if let Some(block) = unit.block {
            let expected = block.contains_lexical_nlr;
            let actual = deps.has_non_local_return || nested_nlr;
            if expected != actual {
                return self.fail(
                    VerifyErrorKind::NonLocalReturnFlag,
                    None,
                    format!("contains_lexical_nlr is {expected} but the code says {actual}"),
                );
            }
            self.check_manifest(block, enclosing, &deps)?;
            deps.has_non_local_return = actual;
        }
        Ok(deps)
    }

    fn check_header(&self, unit: &Unit<'_>, depth: usize) -> Result<(), VerifyError> {
        let header = |message: String| self.error(VerifyErrorKind::Header, None, message);
        if unit.temps.len() != usize::from(unit.num_temps) {
            return Err(header(format!(
                "num_temps is {} but {} slots are declared",
                unit.num_temps,
                unit.temps.len()
            )));
        }
        if unit.num_args > unit.num_temps {
            return Err(header(format!(
                "num_args {} exceeds num_temps {}",
                unit.num_args, unit.num_temps
            )));
        }
        for (i, temp) in unit.temps.iter().enumerate() {
            let is_argument = temp.kind == TempKind::Argument;
            if is_argument != (i < usize::from(unit.num_args)) {
                return Err(header(format!(
                    "slot {i} ({}) is {} but the first {} slots are the arguments",
                    temp.name,
                    temp.kind.label(),
                    unit.num_args
                )));
            }
        }
        if let Some(block) = unit.block {
            if usize::from(block.home_depth) != depth {
                return Err(header(format!(
                    "home_depth is {} but the block is nested {depth} deep",
                    block.home_depth
                )));
            }
            let home = &block.manifest.home_descriptor;
            if home.depth != block.home_depth {
                return Err(header(format!(
                    "home descriptor depth {} differs from home_depth {}",
                    home.depth, block.home_depth
                )));
            }
            if home.has_non_local_return != block.contains_lexical_nlr {
                return Err(header(
                    "home descriptor has_non_local_return differs from contains_lexical_nlr"
                        .to_string(),
                ));
            }
            if home.class_name != self.method.class_name || home.selector != self.method.selector {
                return Err(header(format!(
                    "home descriptor names {}>>{} but the method is {}",
                    home.class_name,
                    home.selector,
                    self.method.reference()
                )));
            }
        }
        Ok(())
    }

    fn decode(&self, unit: &Unit<'_>) -> Result<Vec<(usize, Instruction, usize)>, VerifyError> {
        let mut out = Vec::new();
        let mut pc = 0;
        while pc < unit.bytecodes.len() {
            let (instruction, next) = Instruction::decode(unit.bytecodes, pc)
                .map_err(|e| self.error(VerifyErrorKind::Decode, Some(pc), e.to_string()))?;
            out.push((pc, instruction, next));
            pc = next;
        }
        Ok(out)
    }

    fn check_literal(
        &self,
        unit: &Unit<'_>,
        pc: usize,
        index: u16,
        accept: impl Fn(&Literal) -> bool,
        expected: &str,
    ) -> Result<(), VerifyError> {
        match unit.literals.get(usize::from(index)) {
            None => self.fail(
                VerifyErrorKind::LiteralIndex,
                Some(pc),
                format!(
                    "literal {index} does not exist ({} literals)",
                    unit.literals.len()
                ),
            ),
            Some(literal) if !accept(literal) => self.fail(
                VerifyErrorKind::LiteralKind,
                Some(pc),
                format!("literal {index} is {literal} but {expected} is required"),
            ),
            Some(_) => Ok(()),
        }
    }

    fn check_temporary(&self, unit: &Unit<'_>, pc: usize, index: u16) -> Result<(), VerifyError> {
        if usize::from(index) >= unit.temps.len() {
            return self.fail(
                VerifyErrorKind::TemporaryIndex,
                Some(pc),
                format!(
                    "temporary {index} does not exist ({} slots)",
                    unit.temps.len()
                ),
            );
        }
        Ok(())
    }

    fn check_receiver_variable(&self, pc: usize, index: u16) -> Result<(), VerifyError> {
        if let Some(count) = self.options.instance_variables
            && index >= count
        {
            return self.fail(
                VerifyErrorKind::ReceiverVariableIndex,
                Some(pc),
                format!("receiver variable {index} does not exist ({count} instance variables)"),
            );
        }
        Ok(())
    }

    /// Resolves an outer access to the slot it names.
    fn outer_slot<'t>(
        &self,
        enclosing: &[&'t [TempDecl]],
        pc: usize,
        level: u16,
        index: u16,
    ) -> Result<&'t TempDecl, VerifyError> {
        let depth = enclosing.len();
        if level == 0 || usize::from(level) > depth {
            return self.fail(
                VerifyErrorKind::OuterScope,
                Some(pc),
                format!("scope level {level} does not exist (the block is nested {depth} deep)"),
            );
        }
        let scope = enclosing[depth - usize::from(level)];
        scope.get(usize::from(index)).ok_or_else(|| {
            self.error(
                VerifyErrorKind::OuterScope,
                Some(pc),
                format!(
                    "temporary {index} does not exist at scope level {level} ({} slots)",
                    scope.len()
                ),
            )
        })
    }

    fn check_mutable(&self, pc: usize, slot: &TempDecl, what: &str) -> Result<(), VerifyError> {
        if !slot.kind.is_mutable() {
            return self.fail(
                VerifyErrorKind::ImmutableStore,
                Some(pc),
                format!(
                    // ADR-004.
                    "store into {what} {} which is an {} (immutable binding)",
                    slot.name,
                    slot.kind.label()
                ),
            );
        }
        Ok(())
    }

    /// A send, whose selector literal is a symbol that takes as many arguments as the send has.
    fn check_send(
        &self,
        unit: &Unit<'_>,
        pc: usize,
        instruction: Instruction,
        selector: u16,
        arity: u16,
    ) -> Result<(), VerifyError> {
        self.check_literal(
            unit,
            pc,
            selector,
            |l| matches!(l, Literal::Symbol(_)),
            "a selector symbol",
        )?;
        let literal = &unit.literals[usize::from(selector)];
        if let Literal::Symbol(name) = literal {
            let takes = selector_arity(name.as_bytes());
            if takes != usize::from(arity) {
                return self.fail(
                    VerifyErrorKind::Count,
                    Some(pc),
                    format!("{instruction} has {arity} arguments but {literal} takes {takes}"),
                );
            }
        }
        Ok(())
    }

    fn check_operands(
        &self,
        unit: &Unit<'_>,
        enclosing: &[&[TempDecl]],
        pc: usize,
        instruction: Instruction,
        deps: &mut Dependencies,
    ) -> Result<(), VerifyError> {
        use Instruction as I;
        let in_block = unit.block.is_some();
        match instruction {
            I::PushReceiverVariable(i) => {
                self.check_receiver_variable(pc, i)?;
                deps.references_self = true;
            }
            I::StoreReceiverVariable(i) | I::PopStoreReceiverVariable(i) => {
                self.check_receiver_variable(pc, i)?;
                deps.references_self = true;
            }
            I::PushReceiverVariableByName(_)
            | I::StoreReceiverVariableByName(_)
            | I::PopStoreReceiverVariableByName(_) => {
                return self.fail(
                    VerifyErrorKind::SessionOnly,
                    Some(pc),
                    format!("{instruction} belongs to the session that changed its class's layout"),
                );
            }
            I::PushSelf => deps.references_self = true,
            I::PushTemporary(i) => self.check_temporary(unit, pc, i)?,
            I::StoreTemporary(i) | I::PopStoreTemporary(i) => {
                self.check_temporary(unit, pc, i)?;
                self.check_mutable(pc, &unit.temps[usize::from(i)], "temporary")?;
            }
            I::PopBindTemporary(i) => {
                self.check_temporary(unit, pc, i)?;
                let slot = &unit.temps[usize::from(i)];
                if slot.kind != TempKind::Binding {
                    return self.fail(
                        VerifyErrorKind::InvalidBind,
                        Some(pc),
                        format!(
                            "popBindTemporary into {} which is {} (only bindings are bound)",
                            slot.name,
                            match slot.kind {
                                TempKind::Argument => "an argument",
                                _ => "a temporary",
                            }
                        ),
                    );
                }
            }
            I::PushOuterTemporary { level, index } => {
                let slot = self.outer_slot(enclosing, pc, level, index)?;
                deps.outer.insert((level, index), slot.kind.capture_kind());
            }
            I::StoreOuterTemporary { level, index }
            | I::PopStoreOuterTemporary { level, index } => {
                let slot = self.outer_slot(enclosing, pc, level, index)?;
                self.check_mutable(pc, slot, "outer temporary")?;
                deps.outer.insert((level, index), slot.kind.capture_kind());
            }
            I::PushLiteral(i) => self.check_literal(
                unit,
                pc,
                i,
                |l| !matches!(l, Literal::Block(_)) && !l.is_binding(),
                "a plain literal (blocks use createBlock, bindings use pushGlobal)",
            )?,
            I::PushGlobal(i) | I::StoreGlobal(i) | I::PopStoreGlobal(i) => {
                self.check_literal(unit, pc, i, Literal::is_binding, "a binding literal")?;
            }
            I::Send { selector, arity } => {
                self.check_send(unit, pc, instruction, selector, arity)?;
            }
            I::SuperSend { selector, arity } => {
                self.check_send(unit, pc, instruction, selector, arity)?;
                deps.references_self = true;
            }
            I::CreateBlock { block, copied } => {
                self.check_literal(
                    unit,
                    pc,
                    block,
                    |l| matches!(l, Literal::Block(_)),
                    "a compiled block",
                )?;
                if copied != 0 {
                    return self.fail(
                        VerifyErrorKind::Count,
                        Some(pc),
                        format!("{instruction} copies {copied} values but a block copies none"),
                    );
                }
            }
            I::ReturnMethod if in_block => {
                return self.fail(
                    VerifyErrorKind::InvalidReturn,
                    Some(pc),
                    "returnMethod inside a block (use returnBlock or returnNonLocal)",
                );
            }
            I::ReturnBlock if !in_block => {
                return self.fail(
                    VerifyErrorKind::InvalidReturn,
                    Some(pc),
                    "returnBlock outside a block",
                );
            }
            I::ReturnNonLocal if !in_block => {
                return self.fail(
                    VerifyErrorKind::InvalidReturn,
                    Some(pc),
                    "returnNonLocal outside a block",
                );
            }
            I::ReturnNonLocal => deps.has_non_local_return = true,
            I::ReturnMethod
            | I::ReturnBlock
            | I::PushNil
            | I::PushTrue
            | I::PushFalse
            | I::PushThisContext
            | I::SendSpecial(_)
            | I::Jump(_)
            | I::JumpIfTrue(_)
            | I::JumpIfFalse(_)
            | I::JumpBackward(_)
            | I::Pop
            | I::Dup => {}
        }
        Ok(())
    }

    /// Abstract interpretation of the stack depth over all reachable instructions.
    fn check_stack(
        &self,
        unit: &Unit<'_>,
        instructions: &[(usize, Instruction, usize)],
    ) -> Result<(), VerifyError> {
        if instructions.is_empty() {
            return self.fail(
                VerifyErrorKind::FallsOffEnd,
                None,
                "the code is empty; a method or block ends with a return",
            );
        }
        let position: BTreeMap<usize, usize> = instructions
            .iter()
            .enumerate()
            .map(|(i, (pc, _, _))| (*pc, i))
            .collect();
        let mut depth_at: Vec<Option<i32>> = vec![None; instructions.len()];
        let mut worklist = vec![(0usize, 0i32)];
        let max_stack = i32::from(unit.max_stack);
        while let Some((index, depth)) = worklist.pop() {
            match depth_at[index] {
                Some(known) if known == depth => continue,
                Some(known) => {
                    return self.fail(
                        VerifyErrorKind::InconsistentStackDepth,
                        Some(instructions[index].0),
                        format!("reached with stack depth {known} and {depth}"),
                    );
                }
                None => depth_at[index] = Some(depth),
            }
            let (pc, instruction, next_pc) = instructions[index];
            let (pops, pushes) = instruction.stack_effect();
            let after_pop = depth - i32::from(pops);
            if after_pop < 0 {
                return self.fail(
                    VerifyErrorKind::StackUnderflow,
                    Some(pc),
                    format!("{instruction} needs {pops} values but the stack holds {depth}"),
                );
            }
            let after = after_pop + i32::from(pushes);
            if after > max_stack {
                return self.fail(
                    VerifyErrorKind::StackOverflow,
                    Some(pc),
                    format!("{instruction} raises the stack depth to {after}, above max_stack {max_stack}"),
                );
            }
            if let Some(target) = instruction.jump_target(next_pc) {
                worklist.push((position[&target], after));
            }
            if !instruction.is_terminal() {
                match position.get(&next_pc) {
                    Some(next_index) => worklist.push((*next_index, after)),
                    None => {
                        return self.fail(
                            VerifyErrorKind::FallsOffEnd,
                            Some(pc),
                            format!("{instruction} falls off the end of the code"),
                        );
                    }
                }
            }
        }
        Ok(())
    }

    fn check_manifest(
        &self,
        block: &CompiledBlock,
        enclosing: &[&[TempDecl]],
        deps: &Dependencies,
    ) -> Result<(), VerifyError> {
        let mut expected: BTreeSet<CaptureEntry> = deps
            .outer
            .iter()
            .map(|((level, index), kind)| CaptureEntry {
                name: enclosing[enclosing.len() - usize::from(*level)][usize::from(*index)]
                    .name
                    .clone(),
                kind: *kind,
                scope_level: *level,
                index: *index,
            })
            .collect();
        if deps.references_self {
            expected.insert(CaptureEntry::self_reference());
        }
        let declared: BTreeSet<CaptureEntry> = block.manifest.entries.iter().cloned().collect();
        if declared.len() != block.manifest.entries.len() {
            return self.fail(
                VerifyErrorKind::Manifest,
                None,
                "the manifest lists an entry twice",
            );
        }
        if let Some(missing) = expected.difference(&declared).next() {
            return self.fail(
                VerifyErrorKind::Manifest,
                None,
                format!(
                    "the manifest lacks {} {} (level {}, index {}) which the block or a nested block uses",
                    missing.kind.label(),
                    missing.name,
                    missing.scope_level,
                    missing.index
                ),
            );
        }
        if let Some(extra) = declared.difference(&expected).next() {
            return self.fail(
                VerifyErrorKind::Manifest,
                None,
                format!(
                    "the manifest lists {} {} (level {}, index {}) which the block does not use or misclassifies",
                    extra.kind.label(),
                    extra.name,
                    extra.scope_level,
                    extra.index
                ),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        CaptureManifest, EffectCategory, HomeDescriptor, PrimitiveDecl, SourceSpan,
    };
    use crate::opcode::SpecialSelector;
    use Instruction as I;

    fn code(instructions: &[Instruction]) -> Vec<u8> {
        let mut out = Vec::new();
        for i in instructions {
            i.encode(&mut out);
        }
        out
    }

    fn temps(decls: &[(&str, TempKind)]) -> Vec<TempDecl> {
        decls
            .iter()
            .map(|(name, kind)| TempDecl::new(*name, *kind))
            .collect()
    }

    fn method(
        temps: Vec<TempDecl>,
        literals: Vec<Literal>,
        instructions: &[Instruction],
        max_stack: u16,
    ) -> CompiledMethod {
        let num_args = temps
            .iter()
            .filter(|t| t.kind == TempKind::Argument)
            .count() as u16;
        CompiledMethod {
            selector: "foo:".into(),
            class_name: "Foo".into(),
            num_args,
            num_temps: temps.len() as u16,
            max_stack,
            temps,
            literals,
            bytecodes: code(instructions),
            primitive: None,
            pragmas: vec![],
            source_span: SourceSpan::default(),
        }
    }

    fn block(
        temps: Vec<TempDecl>,
        literals: Vec<Literal>,
        instructions: &[Instruction],
        max_stack: u16,
        entries: Vec<CaptureEntry>,
        depth: u16,
        nlr: bool,
    ) -> CompiledBlock {
        let num_args = temps
            .iter()
            .filter(|t| t.kind == TempKind::Argument)
            .count() as u16;
        CompiledBlock {
            num_args,
            num_temps: temps.len() as u16,
            max_stack,
            temps,
            literals,
            bytecodes: code(instructions),
            manifest: CaptureManifest {
                entries,
                home_descriptor: HomeDescriptor {
                    class_name: "Foo".into(),
                    selector: "foo:".into(),
                    depth,
                    has_non_local_return: nlr,
                },
            },
            contains_lexical_nlr: nlr,
            home_depth: depth,
            source_span: SourceSpan::default(),
        }
    }

    fn entry(name: &str, kind: CaptureKind, level: u16, index: u16) -> CaptureEntry {
        CaptureEntry {
            name: name.into(),
            kind,
            scope_level: level,
            index,
        }
    }

    fn kind_of(result: Result<(), VerifyError>) -> VerifyErrorKind {
        match result {
            Ok(()) => panic!("expected a verification error"),
            Err(error) => {
                // Every error displays its kind and message.
                assert!(error.to_string().contains(&error.message));
                error.kind
            }
        }
    }

    const SYM: fn() -> Literal = || Literal::Symbol("bar".into());

    #[test]
    fn accepts_a_simple_method() {
        // foo: x | t | t := x bar. ^ t + 1
        let m = method(
            temps(&[("x", TempKind::Argument), ("t", TempKind::Temporary)]),
            vec![
                SYM(),
                Literal::Integer {
                    text: "1".into(),
                    value: Some(1),
                },
            ],
            &[
                I::PushTemporary(0),
                I::Send {
                    selector: 0,
                    arity: 0,
                },
                I::PopStoreTemporary(1),
                I::PushTemporary(1),
                I::PushLiteral(1),
                I::SendSpecial(SpecialSelector::Plus),
                I::ReturnMethod,
            ],
            2,
        );
        verify_method(&m).unwrap();
        verify_method_with(
            &m,
            VerifyOptions {
                instance_variables: Some(0),
            },
        )
        .unwrap();
    }

    #[test]
    fn rejects_header_inconsistencies() {
        let mut m = method(
            temps(&[("x", TempKind::Argument)]),
            vec![],
            &[I::PushSelf, I::ReturnMethod],
            1,
        );
        m.num_temps = 3;
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Header);
        let mut m = method(
            temps(&[("x", TempKind::Argument)]),
            vec![],
            &[I::PushSelf, I::ReturnMethod],
            1,
        );
        m.num_args = 2;
        m.num_temps = 2;
        m.temps.push(TempDecl::new("t", TempKind::Temporary));
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Header);
        // An argument after a temporary.
        let m = method(
            temps(&[("t", TempKind::Temporary), ("x", TempKind::Argument)]),
            vec![],
            &[I::PushSelf, I::ReturnMethod],
            1,
        );
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Header);
        let mut m = method(temps(&[]), vec![], &[I::PushSelf, I::ReturnMethod], 1);
        m.num_args = 1;
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Header);
    }

    #[test]
    fn rejects_bad_decoding_and_operands() {
        let m = method(temps(&[]), vec![], &[I::PushSelf, I::ReturnMethod], 1);
        let mut broken = m.clone();
        broken.bytecodes = vec![0x77];
        assert_eq!(kind_of(verify_method(&broken)), VerifyErrorKind::Decode);
        broken.bytecodes = vec![0x01];
        assert_eq!(kind_of(verify_method(&broken)), VerifyErrorKind::Decode);

        let check = |instructions: &[Instruction], literals: Vec<Literal>, expected| {
            let m = method(
                temps(&[("x", TempKind::Argument), ("t", TempKind::Temporary)]),
                literals,
                instructions,
                4,
            );
            assert_eq!(kind_of(verify_method(&m)), expected, "{instructions:?}");
        };
        check(
            &[I::PushLiteral(0), I::ReturnMethod],
            vec![],
            VerifyErrorKind::LiteralIndex,
        );
        check(
            &[I::PushTemporary(2), I::ReturnMethod],
            vec![],
            VerifyErrorKind::TemporaryIndex,
        );
        check(
            &[
                I::PushSelf,
                I::PopStoreTemporary(5),
                I::PushSelf,
                I::ReturnMethod,
            ],
            vec![],
            VerifyErrorKind::TemporaryIndex,
        );
        check(
            &[
                I::PushSelf,
                I::Send {
                    selector: 0,
                    arity: 0,
                },
                I::ReturnMethod,
            ],
            vec![Literal::Nil],
            VerifyErrorKind::LiteralKind,
        );
        check(
            &[
                I::PushSelf,
                I::SuperSend {
                    selector: 0,
                    arity: 0,
                },
                I::ReturnMethod,
            ],
            vec![Literal::Nil],
            VerifyErrorKind::LiteralKind,
        );
        check(
            &[I::PushGlobal(0), I::ReturnMethod],
            vec![Literal::Nil],
            VerifyErrorKind::LiteralKind,
        );
        check(
            &[I::PushLiteral(0), I::ReturnMethod],
            vec![Literal::Global("X".into())],
            VerifyErrorKind::LiteralKind,
        );
        check(
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            vec![Literal::Nil],
            VerifyErrorKind::LiteralKind,
        );
        check(
            &[
                I::PushOuterTemporary { level: 1, index: 0 },
                I::ReturnMethod,
            ],
            vec![],
            VerifyErrorKind::OuterScope,
        );
        check(
            &[I::PushSelf, I::Jump(7), I::ReturnMethod],
            vec![],
            VerifyErrorKind::JumpTarget,
        );
        check(
            &[I::PushSelf, I::Jump(1), I::ReturnMethod],
            vec![],
            VerifyErrorKind::JumpTarget,
        );
        check(
            &[I::PushSelf, I::JumpBackward(9), I::ReturnMethod],
            vec![],
            VerifyErrorKind::JumpTarget,
        );
        // A jump into the middle of an ext-prefixed instruction.
        check(
            &[
                I::PushSelf,
                I::Jump(3),
                I::PushLiteral(300),
                I::ReturnMethod,
            ],
            vec![],
            VerifyErrorKind::JumpTarget,
        );
        check(&[I::ReturnBlock], vec![], VerifyErrorKind::InvalidReturn);
        check(
            &[I::PushSelf, I::ReturnNonLocal],
            vec![],
            VerifyErrorKind::InvalidReturn,
        );
        // Receiver variables are checked only when the count is known.
        let m = method(
            temps(&[]),
            vec![],
            &[I::PushReceiverVariable(3), I::ReturnMethod],
            1,
        );
        verify_method(&m).unwrap();
        assert_eq!(
            kind_of(verify_method_with(
                &m,
                VerifyOptions {
                    instance_variables: Some(3)
                }
            )),
            VerifyErrorKind::ReceiverVariableIndex
        );
        let m = method(
            temps(&[]),
            vec![],
            &[
                I::PushSelf,
                I::PopStoreReceiverVariable(0),
                I::PushSelf,
                I::ReturnMethod,
            ],
            1,
        );
        assert_eq!(
            kind_of(verify_method_with(
                &m,
                VerifyOptions {
                    instance_variables: Some(0)
                }
            )),
            VerifyErrorKind::ReceiverVariableIndex
        );
    }

    #[test]
    fn rejects_stack_misuse() {
        let check = |instructions: &[Instruction], max_stack, expected| {
            let m = method(
                temps(&[("t", TempKind::Temporary)]),
                vec![Literal::Symbol("bar:".into())],
                instructions,
                max_stack,
            );
            assert_eq!(kind_of(verify_method(&m)), expected, "{instructions:?}");
        };
        check(&[I::ReturnMethod], 1, VerifyErrorKind::StackUnderflow);
        check(
            &[I::Pop, I::PushSelf, I::ReturnMethod],
            1,
            VerifyErrorKind::StackUnderflow,
        );
        check(
            &[
                I::PushSelf,
                I::Send {
                    selector: 0,
                    arity: 1,
                },
                I::ReturnMethod,
            ],
            2,
            VerifyErrorKind::StackUnderflow,
        );
        check(
            &[I::PushSelf, I::PushSelf, I::ReturnMethod],
            1,
            VerifyErrorKind::StackOverflow,
        );
        check(
            &[I::PushSelf, I::Dup, I::ReturnMethod],
            1,
            VerifyErrorKind::StackOverflow,
        );
        check(&[I::PushSelf], 1, VerifyErrorKind::FallsOffEnd);
        check(&[I::PushSelf, I::Pop], 1, VerifyErrorKind::FallsOffEnd);
        check(&[], 0, VerifyErrorKind::FallsOffEnd);
        // if-join with different depths: true branch pushes two values, false one.
        check(
            &[
                I::PushTrue,
                I::JumpIfFalse(2),
                I::PushNil,
                I::PushNil,
                I::ReturnMethod,
            ],
            3,
            VerifyErrorKind::InconsistentStackDepth,
        );
        // A consistent join is fine.
        let m = method(
            temps(&[]),
            vec![],
            &[
                I::PushTrue,
                I::JumpIfFalse(4),
                I::PushNil,
                I::Jump(1),
                I::PushTrue,
                I::ReturnMethod,
            ],
            1,
        );
        verify_method(&m).unwrap();
        // Unreachable code is not analysed for depth but is decoded and checked.
        let m = method(
            temps(&[]),
            vec![],
            &[I::PushNil, I::ReturnMethod, I::Pop, I::Pop, I::ReturnMethod],
            1,
        );
        verify_method(&m).unwrap();
        let m = method(
            temps(&[]),
            vec![],
            &[I::PushNil, I::ReturnMethod, I::PushTemporary(7)],
            1,
        );
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::TemporaryIndex);
        // A loop: depth is consistent at the backward target.
        let m = method(
            temps(&[]),
            vec![],
            &[
                I::PushTrue,        // 0
                I::JumpIfFalse(5),  // 1 -> 9
                I::PushNil,         // 4
                I::Pop,             // 5
                I::JumpBackward(9), // 6 -> 0  (next pc 9, 9 - 9 = 0)
                I::PushNil,         // 9
                I::ReturnMethod,    // 10
            ],
            1,
        );
        verify_method(&m).unwrap();
    }

    #[test]
    fn rejects_stores_into_immutable_bindings() {
        let check = |instructions: &[Instruction], expected| {
            let m = method(
                temps(&[
                    ("x", TempKind::Argument),
                    ("t", TempKind::Temporary),
                    ("b", TempKind::Binding),
                ]),
                vec![],
                instructions,
                2,
            );
            assert_eq!(kind_of(verify_method(&m)), expected, "{instructions:?}");
        };
        check(
            &[I::PushNil, I::StoreTemporary(0), I::ReturnMethod],
            VerifyErrorKind::ImmutableStore,
        );
        check(
            &[
                I::PushNil,
                I::PopStoreTemporary(0),
                I::PushNil,
                I::ReturnMethod,
            ],
            VerifyErrorKind::ImmutableStore,
        );
        check(
            &[
                I::PushNil,
                I::PopStoreTemporary(2),
                I::PushNil,
                I::ReturnMethod,
            ],
            VerifyErrorKind::ImmutableStore,
        );
        check(
            &[
                I::PushNil,
                I::PopBindTemporary(0),
                I::PushNil,
                I::ReturnMethod,
            ],
            VerifyErrorKind::InvalidBind,
        );
        check(
            &[
                I::PushNil,
                I::PopBindTemporary(1),
                I::PushNil,
                I::ReturnMethod,
            ],
            VerifyErrorKind::InvalidBind,
        );
        // Binding and storing into the right slots is accepted.
        let m = method(
            temps(&[
                ("x", TempKind::Argument),
                ("t", TempKind::Temporary),
                ("b", TempKind::Binding),
            ]),
            vec![],
            &[
                I::PushTemporary(0),
                I::PopBindTemporary(2),
                I::PushTemporary(2),
                I::StoreTemporary(1),
                I::ReturnMethod,
            ],
            1,
        );
        verify_method(&m).unwrap();
    }

    #[test]
    fn checks_blocks_outer_access_and_manifests() {
        // foo: x | t | ^ [ :y | t := x. [ y. self ] ]
        let inner_ok = || {
            block(
                temps(&[]),
                vec![],
                &[
                    I::PushOuterTemporary { level: 1, index: 0 },
                    I::Pop,
                    I::PushSelf,
                    I::ReturnBlock,
                ],
                1,
                vec![
                    entry("y", CaptureKind::ImmutableBinding, 1, 0),
                    CaptureEntry::self_reference(),
                ],
                2,
                false,
            )
        };
        let outer = |inner: CompiledBlock, entries: Vec<CaptureEntry>| {
            block(
                temps(&[("y", TempKind::Argument)]),
                vec![Literal::Block(Box::new(inner))],
                &[
                    I::PushOuterTemporary { level: 1, index: 0 },
                    I::PopStoreOuterTemporary { level: 1, index: 1 },
                    I::CreateBlock {
                        block: 0,
                        copied: 0,
                    },
                    I::ReturnBlock,
                ],
                1,
                entries,
                1,
                false,
            )
        };
        let method_with = |outer: CompiledBlock| {
            method(
                temps(&[("x", TempKind::Argument), ("t", TempKind::Temporary)]),
                vec![Literal::Block(Box::new(outer))],
                &[
                    I::CreateBlock {
                        block: 0,
                        copied: 0,
                    },
                    I::ReturnMethod,
                ],
                1,
            )
        };
        let good_entries = || {
            vec![
                entry("x", CaptureKind::ImmutableBinding, 1, 0),
                entry("t", CaptureKind::MutableCell, 1, 1),
                CaptureEntry::self_reference(),
            ]
        };
        verify_method(&method_with(outer(inner_ok(), good_entries()))).unwrap();

        // Missing self (propagated from the nested block).
        let entries = vec![
            entry("x", CaptureKind::ImmutableBinding, 1, 0),
            entry("t", CaptureKind::MutableCell, 1, 1),
        ];
        let err = verify_method(&method_with(outer(inner_ok(), entries))).unwrap_err();
        assert_eq!(err.kind, VerifyErrorKind::Manifest);
        assert_eq!(err.block_path, [0]);
        assert!(err.message.contains("lacks self"), "{err}");
        // Misclassified kind.
        let entries = vec![
            entry("x", CaptureKind::MutableCell, 1, 0),
            entry("t", CaptureKind::MutableCell, 1, 1),
            CaptureEntry::self_reference(),
        ];
        assert_eq!(
            kind_of(verify_method(&method_with(outer(inner_ok(), entries)))),
            VerifyErrorKind::Manifest
        );
        // Wrong name.
        let entries = vec![
            entry("z", CaptureKind::ImmutableBinding, 1, 0),
            entry("t", CaptureKind::MutableCell, 1, 1),
            CaptureEntry::self_reference(),
        ];
        assert_eq!(
            kind_of(verify_method(&method_with(outer(inner_ok(), entries)))),
            VerifyErrorKind::Manifest
        );
        // An unused entry.
        let mut entries = good_entries();
        entries.push(entry("x", CaptureKind::ImmutableBinding, 1, 0));
        let err = verify_method(&method_with(outer(inner_ok(), entries))).unwrap_err();
        assert_eq!(err.kind, VerifyErrorKind::Manifest);
        assert!(err.message.contains("twice"), "{err}");
        let mut entries = good_entries();
        entries.push(entry("extra", CaptureKind::MutableCell, 1, 1));
        assert_eq!(
            kind_of(verify_method(&method_with(outer(inner_ok(), entries)))),
            VerifyErrorKind::Manifest
        );
        // The nested block's own manifest must be exact too, and errors carry the path.
        let mut inner = inner_ok();
        inner.manifest.entries.pop();
        let err = verify_method(&method_with(outer(inner, good_entries()))).unwrap_err();
        assert_eq!(err.kind, VerifyErrorKind::Manifest);
        assert_eq!(err.block_path, [0, 0]);
        assert!(
            err.to_string().starts_with("Manifest in block 0/0: "),
            "{err}"
        );
        // Outer level beyond the chain, and an outer index beyond the scope.
        let mut inner = inner_ok();
        inner.bytecodes = code(&[I::PushOuterTemporary { level: 3, index: 0 }, I::ReturnBlock]);
        assert_eq!(
            kind_of(verify_method(&method_with(outer(inner, good_entries())))),
            VerifyErrorKind::OuterScope
        );
        let mut inner = inner_ok();
        inner.bytecodes = code(&[I::PushOuterTemporary { level: 2, index: 2 }, I::ReturnBlock]);
        assert_eq!(
            kind_of(verify_method(&method_with(outer(inner, good_entries())))),
            VerifyErrorKind::OuterScope
        );
        // A store into an outer argument.
        let mut inner = inner_ok();
        inner.bytecodes = code(&[
            I::PushNil,
            I::StoreOuterTemporary { level: 2, index: 0 },
            I::ReturnBlock,
        ]);
        assert_eq!(
            kind_of(verify_method(&method_with(outer(inner, good_entries())))),
            VerifyErrorKind::ImmutableStore
        );
        // returnMethod inside a block.
        let mut inner = inner_ok();
        inner.bytecodes = code(&[I::PushNil, I::ReturnMethod]);
        assert_eq!(
            kind_of(verify_method(&method_with(outer(inner, good_entries())))),
            VerifyErrorKind::InvalidReturn
        );
    }

    #[test]
    fn checks_block_headers_and_nlr_flags() {
        let make = |depth: u16, nlr: bool, instructions: &[Instruction]| {
            let b = block(temps(&[]), vec![], instructions, 1, vec![], depth, nlr);
            method(
                temps(&[]),
                vec![Literal::Block(Box::new(b))],
                &[
                    I::CreateBlock {
                        block: 0,
                        copied: 0,
                    },
                    I::ReturnMethod,
                ],
                1,
            )
        };
        verify_method(&make(1, false, &[I::PushNil, I::ReturnBlock])).unwrap();
        verify_method(&make(1, true, &[I::PushNil, I::ReturnNonLocal])).unwrap();
        assert_eq!(
            kind_of(verify_method(&make(
                2,
                false,
                &[I::PushNil, I::ReturnBlock]
            ))),
            VerifyErrorKind::Header
        );
        assert_eq!(
            kind_of(verify_method(&make(
                1,
                false,
                &[I::PushNil, I::ReturnNonLocal]
            ))),
            VerifyErrorKind::NonLocalReturnFlag
        );
        assert_eq!(
            kind_of(verify_method(&make(1, true, &[I::PushNil, I::ReturnBlock]))),
            VerifyErrorKind::NonLocalReturnFlag
        );
        // Home descriptor disagreements.
        let mut m = make(1, false, &[I::PushNil, I::ReturnBlock]);
        let Literal::Block(b) = &mut m.literals[0] else {
            unreachable!()
        };
        b.manifest.home_descriptor.depth = 2;
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Header);
        let mut m = make(1, false, &[I::PushNil, I::ReturnBlock]);
        let Literal::Block(b) = &mut m.literals[0] else {
            unreachable!()
        };
        b.manifest.home_descriptor.has_non_local_return = true;
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Header);
        let mut m = make(1, false, &[I::PushNil, I::ReturnBlock]);
        let Literal::Block(b) = &mut m.literals[0] else {
            unreachable!()
        };
        b.manifest.home_descriptor.selector = "other".into();
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Header);
        // An NLR in a nested block propagates to the enclosing block's flag.
        let inner = block(
            temps(&[]),
            vec![],
            &[I::PushNil, I::ReturnNonLocal],
            1,
            vec![],
            2,
            true,
        );
        let outer_wrong = block(
            temps(&[]),
            vec![Literal::Block(Box::new(inner.clone()))],
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnBlock,
            ],
            1,
            vec![],
            1,
            false,
        );
        let m = method(
            temps(&[]),
            vec![Literal::Block(Box::new(outer_wrong))],
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            1,
        );
        assert_eq!(
            kind_of(verify_method(&m)),
            VerifyErrorKind::NonLocalReturnFlag
        );
        let outer_right = block(
            temps(&[]),
            vec![Literal::Block(Box::new(inner))],
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnBlock,
            ],
            1,
            vec![],
            1,
            true,
        );
        let m = method(
            temps(&[]),
            vec![Literal::Block(Box::new(outer_right))],
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 0,
                },
                I::ReturnMethod,
            ],
            1,
        );
        verify_method(&m).unwrap();
        // createBlock copies no value.
        let b = block(
            temps(&[]),
            vec![],
            &[I::PushNil, I::ReturnBlock],
            1,
            vec![],
            1,
            false,
        );
        let m = method(
            temps(&[]),
            vec![Literal::Block(Box::new(b))],
            &[
                I::CreateBlock {
                    block: 0,
                    copied: 1,
                },
                I::ReturnMethod,
            ],
            1,
        );
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::Count);
    }

    #[test]
    fn a_send_has_its_selectors_arguments() {
        for (selector, takes) in [
            ("bar", 0),
            ("+", 1),
            ("bar:", 1),
            ("bar:baz:", 2),
            ("änder", 0),
            ("ändere:", 1),
            ("ändere:zu:", 2),
            ("_x", 0),
            ("×", 1),
            ("a b", 0),
            ("", 0),
        ] {
            for arity in 0..4 {
                for send in [
                    I::Send { selector: 0, arity },
                    I::SuperSend { selector: 0, arity },
                ] {
                    // Enough values for any of the counts, and more than some of them need.
                    let mut instructions = vec![I::PushSelf; 4];
                    instructions.extend([send, I::ReturnMethod]);
                    let m = method(
                        temps(&[]),
                        vec![Literal::Symbol(selector.into())],
                        &instructions,
                        4,
                    );
                    let verdict = verify_method(&m);
                    if arity == takes {
                        verdict.unwrap();
                    } else {
                        assert_eq!(
                            kind_of(verdict),
                            VerifyErrorKind::Count,
                            "{selector} {arity}"
                        );
                    }
                }
            }
        }
        let m = method(
            temps(&[]),
            vec![Literal::Nil, Literal::Symbol("at:put:".into())],
            &[
                I::PushSelf,
                I::Send {
                    selector: 1,
                    arity: 0,
                },
                I::ReturnMethod,
            ],
            1,
        );
        assert_eq!(
            verify_method(&m).unwrap_err().to_string(),
            "Count at pc 1: send 1 0 has 0 arguments but #at:put: takes 2"
        );
    }

    #[test]
    fn primitive_methods_still_need_a_body() {
        let mut m = method(temps(&[]), vec![], &[I::PushSelf, I::ReturnMethod], 1);
        m.primitive = Some(PrimitiveDecl {
            name: "foo".into(),
            module: None,
            effect: EffectCategory::Pure,
            error_variable: None,
        });
        verify_method(&m).unwrap();
        m.bytecodes.clear();
        assert_eq!(kind_of(verify_method(&m)), VerifyErrorKind::FallsOffEnd);
    }

    /// `[:x | [:x | … [:x | x] …]]`, each block but the innermost reading its outer block's `x`.
    fn nested_blocks(levels: u16) -> CompiledMethod {
        let create = I::CreateBlock {
            block: 0,
            copied: 0,
        };
        let x = || temps(&[("x", TempKind::Argument)]);
        let mut inner = block(
            x(),
            vec![],
            &[I::PushTemporary(0), I::ReturnBlock],
            1,
            vec![],
            levels,
            false,
        );
        for depth in (1..levels).rev() {
            let outer = (depth > 1).then_some(I::PushOuterTemporary { level: 1, index: 0 });
            let reads = outer.map(|_| entry("x", CaptureKind::ImmutableBinding, 1, 0));
            let mut instructions: Vec<_> = outer.into_iter().flat_map(|i| [i, I::Pop]).collect();
            instructions.extend([create, I::ReturnBlock]);
            inner = block(
                x(),
                vec![Literal::Block(Box::new(inner))],
                &instructions,
                1,
                reads.into_iter().collect(),
                depth,
                false,
            );
        }
        method(
            vec![],
            vec![Literal::Block(Box::new(inner))],
            &[create, I::ReturnMethod],
            1,
        )
    }

    /// Nested blocks are verified in a loop, and an error names the way to its block.
    #[test]
    fn blocks_nested_as_deep_as_the_format_counts_need_no_native_stack() {
        let small = std::thread::Builder::new().stack_size(128 << 10);
        let done = small.spawn(|| {
            let mut deep = nested_blocks(u16::MAX);
            verify_method(&deep).unwrap();
            let mut literal = &mut deep.literals[0];
            for _ in 1..1000 {
                let Literal::Block(block) = literal else {
                    panic!("a block")
                };
                literal = &mut block.literals[0];
            }
            let Literal::Block(block) = literal else {
                panic!("a block")
            };
            block.manifest.entries.clear();
            let error = verify_method(&deep).unwrap_err();
            assert_eq!(error.kind, VerifyErrorKind::Manifest);
            assert_eq!(error.block_path, vec![0; 1000]);
        });
        done.unwrap().join().unwrap();
    }

    #[test]
    fn nested_blocks_are_disassembled_without_native_stack() {
        let small = std::thread::Builder::new().stack_size(64 << 10);
        let done = small.spawn(|| {
            let text = crate::disassemble_method(&nested_blocks(1000));
            let innermost = format!("\n{}[1000] block 0 depth 1000\n", "  ".repeat(40));
            assert!(text.contains(&innermost));
            assert_eq!(text.matches("block 0 depth ").count(), 1000);
        });
        done.unwrap().join().unwrap();
    }
}
