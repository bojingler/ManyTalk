//! A disassembler producing stable text for golden tests and tools.
//!
//! Format (one method, then every nested block depth first):
//!
//! ```text
//! method Point>>+ aPoint
//!   arguments 1 temporaries 1 max-stack 3
//!   temps aPoint(argument)
//!   primitive #name module #Mod effect pure error ec      (only for primitive methods)
//!   pragma <foo: 1>                                        (one line per pragma)
//!   literals
//!     0 #x
//!     1 <block>
//!   code
//!      0 pushReceiverVariable 0
//!      2 pushTemporary 0                   ; aPoint
//!      4 send 0 0                          ; #x
//!      7 returnMethod
//!   block 1 depth 1
//!     arguments 0 temporaries 0 max-stack 1 nlr false
//!     manifest x (mutable cell, level 1, index 1); self
//!     literals
//!     code
//!        0 pushSelf
//!        1 returnBlock
//! ```
//!
//! Instruction lines are `pc` right-aligned in five columns, a space, the mnemonic and
//! operands padded to 36 columns and, where helpful, `; annotation` naming the temporary,
//! literal, selector or jump target. Trailing spaces are never emitted.
//!
//! A line is indented by two spaces for each of its levels, up to 40 of them. A deeper line has the
//! spaces of level 40 and then its own level in brackets, `[41] code`.

use std::fmt::Write;

use crate::model::{CaptureKind, CompiledBlock, CompiledMethod, Literal, TempDecl};
use crate::opcode::Instruction;

/// The characters, beside white space and control characters, that end a name in the text of a method
/// or begin something else there.
pub const NO_PART_OF_A_NAME: &str = "();'<>";

/// Whether [`disassemble_method`] can write `name` as it is, without quotes: it is not empty and has
/// neither white space, a control character nor one of `refused`, mostly [`NO_PART_OF_A_NAME`]. With
/// another one two methods with other code could have one text, so the compilers refuse it in a
/// `primitive:` pragma, whose names may be any Symbols, and the assembly in a model made by hand. All
/// other names of a source are identifiers; one that a compiler makes, `limit#1`, passes.
pub fn is_plain_name(name: &str, refused: &str) -> bool {
    let ends = |c: char| c.is_whitespace() || c.is_control() || refused.contains(c);
    !name.is_empty() && !name.contains(ends)
}

/// The deepest level that is shown by spaces alone. Blocks one in another would make the text grow
/// with the square of their depth: 4,000 of them with 10,000 sends in the innermost, 66 KB of
/// source, made 370 MB.
const DEEPEST_INDENT: usize = 40;

/// What stands before a line of level `level`: two spaces for each level, and beyond
/// [`DEEPEST_INDENT`] the spaces of that level and then the line's own, as in `[41] `. So the text
/// says of every line how deep it is, and two methods that differ in a depth alone have two texts.
///
/// That holds for who reads the text from its start, not line by line. A String or a quoted Symbol
/// is written with its line breaks, so it may hold what looks like such a line. But its quotes are
/// doubled, so the reader knows where it ends.
fn indentation(level: usize) -> String {
    let mut indent = "  ".repeat(level.min(DEEPEST_INDENT));
    if level > DEEPEST_INDENT {
        let _ = write!(indent, "[{level}] ");
    }
    indent
}

/// Disassembles a method and all of its blocks.
///
/// **The text is part of a lasting identity.** TESSERA names the code of a block request by a hash over
/// it (`tessera/docs/edition.md`, section 3), which a home records with the request. So a change of a
/// single character here makes a request sent again after an update look like another one under the
/// same key: it needs a new version of TESSERA's profile and its edition. And two methods whose code
/// differs in anything that is shown must have two texts, in the depth of a block too: every line
/// deeper than 40 levels names its own.
pub fn disassemble_method(method: &CompiledMethod) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "method {}", method.reference());
    let _ = writeln!(
        out,
        "  arguments {} temporaries {} max-stack {}",
        method.num_args, method.num_temps, method.max_stack
    );
    write_temps(&mut out, "  ", &method.temps);
    if let Some(primitive) = &method.primitive {
        let _ = write!(out, "  primitive #{}", primitive.name);
        if let Some(module) = &primitive.module {
            let _ = write!(out, " module #{module}");
        }
        let _ = write!(out, " effect {}", primitive.effect.symbol());
        if let Some(error) = &primitive.error_variable {
            let _ = write!(out, " error {error}");
        }
        out.push('\n');
    }
    for pragma in &method.pragmas {
        let _ = write!(out, "  pragma <");
        write_pragma(&mut out, &pragma.selector, &pragma.arguments);
        out.push_str(">\n");
    }
    let chain: Vec<&[TempDecl]> = vec![&method.temps];
    write_literals(&mut out, "  ", &method.literals);
    write_code(&mut out, "  ", &method.bytecodes, &method.literals, &chain);
    write_blocks(&mut out, &method.literals, &method.temps);
    out
}

/// Disassembles the code of one unit without its blocks or headers; `temps` are the
/// unit's own slots, used to annotate temporary accesses.
pub fn disassemble_code(bytecodes: &[u8], literals: &[Literal], temps: &[TempDecl]) -> String {
    let mut out = String::new();
    let chain: Vec<&[TempDecl]> = vec![temps];
    write_instructions(&mut out, "", bytecodes, literals, &chain);
    out
}

fn write_pragma(out: &mut String, selector: &str, arguments: &[Literal]) {
    if arguments.is_empty() {
        out.push_str(selector);
        return;
    }
    let parts: Vec<&str> = selector.split_inclusive(':').collect();
    if parts.len() == arguments.len() && selector.ends_with(':') {
        for (i, (part, argument)) in parts.iter().zip(arguments).enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let _ = write!(out, "{part} {argument}");
        }
    } else {
        // A binary pragma: `<+ 1>`.
        let _ = write!(out, "{selector}");
        for argument in arguments {
            let _ = write!(out, " {argument}");
        }
    }
}

fn write_temps(out: &mut String, indent: &str, temps: &[TempDecl]) {
    if temps.is_empty() {
        return;
    }
    let _ = write!(out, "{indent}temps");
    for temp in temps {
        let _ = write!(out, " {}({})", temp.name, temp.kind.label());
    }
    out.push('\n');
}

fn write_literals(out: &mut String, indent: &str, literals: &[Literal]) {
    let _ = writeln!(out, "{indent}literals");
    for (i, literal) in literals.iter().enumerate() {
        let _ = writeln!(out, "{indent}  {i} {literal}");
    }
}

fn write_code(
    out: &mut String,
    indent: &str,
    bytecodes: &[u8],
    literals: &[Literal],
    chain: &[&[TempDecl]],
) {
    let _ = writeln!(out, "{indent}code");
    write_instructions(out, indent, bytecodes, literals, chain);
}

fn write_instructions(
    out: &mut String,
    indent: &str,
    bytecodes: &[u8],
    literals: &[Literal],
    chain: &[&[TempDecl]],
) {
    let mut pc = 0;
    while pc < bytecodes.len() {
        match Instruction::decode(bytecodes, pc) {
            Ok((instruction, next)) => {
                let text = instruction.to_string();
                let annotation = annotate(instruction, next, literals, chain);
                let _ = write!(out, "{indent}  {pc:>5} ");
                match annotation {
                    Some(note) => {
                        let _ = writeln!(out, "{text:<36}; {note}");
                    }
                    None => {
                        let _ = writeln!(out, "{text}");
                    }
                }
                pc = next;
            }
            Err(error) => {
                let _ = writeln!(out, "{indent}  {pc:>5} <{error}>");
                return;
            }
        }
    }
}

fn temp_name(chain: &[&[TempDecl]], level: u16, index: u16) -> Option<String> {
    let scope = chain.len().checked_sub(1 + usize::from(level))?;
    chain[scope].get(usize::from(index)).map(|t| t.name.clone())
}

fn literal_text(literals: &[Literal], index: u16) -> Option<String> {
    literals.get(usize::from(index)).map(ToString::to_string)
}

fn annotate(
    instruction: Instruction,
    next_pc: usize,
    literals: &[Literal],
    chain: &[&[TempDecl]],
) -> Option<String> {
    use Instruction as I;
    match instruction {
        I::PushTemporary(i)
        | I::StoreTemporary(i)
        | I::PopStoreTemporary(i)
        | I::PopBindTemporary(i) => temp_name(chain, 0, i),
        I::PushOuterTemporary { level, index }
        | I::StoreOuterTemporary { level, index }
        | I::PopStoreOuterTemporary { level, index } => temp_name(chain, level, index),
        I::PushLiteral(i) | I::PushGlobal(i) | I::StoreGlobal(i) | I::PopStoreGlobal(i) => {
            literal_text(literals, i)
        }
        I::Send { selector, .. } | I::SuperSend { selector, .. } => {
            literal_text(literals, selector)
        }
        I::SendSpecial(special) => Some(format!("#{}", special.selector())),
        I::CreateBlock { block, .. } => Some(format!("block {block}")),
        I::Jump(_) | I::JumpIfTrue(_) | I::JumpIfFalse(_) | I::JumpBackward(_) => instruction
            .jump_target(next_pc)
            .map(|target| format!("-> {target}")),
        _ => None,
    }
}

/// Writes the blocks in `literals` and those nested in them, depth first; a nested block takes a
/// turn of this loop, not a native frame. `temps` are the slots of the method.
fn write_blocks(out: &mut String, literals: &[Literal], temps: &[TempDecl]) {
    let mut chain = vec![temps];
    let mut open = vec![literals.iter().enumerate()];
    while let Some(literals) = open.last_mut() {
        match literals.next() {
            Some((index, Literal::Block(block))) => {
                chain.push(&block.temps);
                write_block(out, open.len(), index, block, &chain);
                open.push(block.literals.iter().enumerate());
            }
            Some(_) => {}
            None => {
                open.pop();
                chain.pop();
            }
        }
    }
}

/// Writes one block without those nested in it: its first line at `level`, the others one deeper.
/// `chain` ends with its own slots.
fn write_block(
    out: &mut String,
    level: usize,
    index: usize,
    block: &CompiledBlock,
    chain: &[&[TempDecl]],
) {
    let indent = indentation(level);
    let _ = writeln!(out, "{indent}block {index} depth {}", block.home_depth);
    let inner = indentation(level + 1);
    let _ = writeln!(
        out,
        "{inner}arguments {} temporaries {} max-stack {} nlr {}",
        block.num_args, block.num_temps, block.max_stack, block.contains_lexical_nlr
    );
    write_temps(out, &inner, &block.temps);
    let _ = write!(out, "{inner}manifest");
    if block.manifest.entries.is_empty() {
        out.push_str(" (none)");
    }
    for (i, entry) in block.manifest.entries.iter().enumerate() {
        if i > 0 {
            out.push(';');
        }
        if entry.kind == CaptureKind::SelfReference {
            out.push_str(" self");
        } else {
            let _ = write!(
                out,
                " {} ({}, level {}, index {})",
                entry.name,
                entry.kind.label(),
                entry.scope_level,
                entry.index
            );
        }
    }
    out.push('\n');
    write_literals(out, &inner, &block.literals);
    write_code(out, &inner, &block.bytecodes, &block.literals, chain);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        CaptureEntry, CaptureManifest, EffectCategory, HomeDescriptor, PragmaDecl, PrimitiveDecl,
        SourceSpan, TempKind,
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

    #[test]
    fn disassembles_a_method_with_a_block() {
        let inner = CompiledBlock {
            num_args: 1,
            num_temps: 1,
            max_stack: 2,
            temps: vec![TempDecl::new("each", TempKind::Argument)],
            literals: vec![Literal::Symbol("foo:".into())],
            bytecodes: code(&[
                I::PushOuterTemporary { level: 1, index: 1 },
                I::PushTemporary(0),
                I::Send {
                    selector: 0,
                    arity: 1,
                },
                I::PopStoreOuterTemporary { level: 1, index: 1 },
                I::PushSelf,
                I::ReturnNonLocal,
            ]),
            manifest: CaptureManifest {
                entries: vec![
                    CaptureEntry {
                        name: "t".into(),
                        kind: CaptureKind::MutableCell,
                        scope_level: 1,
                        index: 1,
                    },
                    CaptureEntry::self_reference(),
                ],
                home_descriptor: HomeDescriptor {
                    class_name: "Foo".into(),
                    selector: "bar:".into(),
                    depth: 1,
                    has_non_local_return: true,
                },
            },
            contains_lexical_nlr: true,
            home_depth: 1,
            source_span: SourceSpan::default(),
        };
        let method = CompiledMethod {
            selector: "bar:".into(),
            class_name: "Foo".into(),
            num_args: 1,
            num_temps: 2,
            max_stack: 3,
            temps: vec![
                TempDecl::new("x", TempKind::Argument),
                TempDecl::new("t", TempKind::Temporary),
            ],
            literals: vec![
                Literal::Integer {
                    text: "1".into(),
                    value: Some(1),
                },
                Literal::Block(Box::new(inner)),
                Literal::Global("Array".into()),
                Literal::Symbol("with:".into()),
            ],
            bytecodes: code(&[
                I::PushTemporary(0),
                I::PushLiteral(0),
                I::SendSpecial(SpecialSelector::Plus),
                I::PopStoreTemporary(1),
                I::PushTrue,
                I::JumpIfFalse(6),
                I::CreateBlock {
                    block: 1,
                    copied: 0,
                },
                I::Jump(1),
                I::PushNil,
                I::Pop,
                I::PushGlobal(2),
                I::PushTemporary(1),
                I::Send {
                    selector: 3,
                    arity: 1,
                },
                I::ReturnMethod,
            ]),
            primitive: Some(PrimitiveDecl {
                name: "foo".into(),
                module: Some("Mod".into()),
                effect: EffectCategory::Pure,
                error_variable: Some("ec".into()),
            }),
            pragmas: vec![
                PragmaDecl {
                    selector: "conforms:".into(),
                    arguments: vec![Literal::String("F-1".into())],
                },
                PragmaDecl {
                    selector: "flag".into(),
                    arguments: vec![],
                },
                PragmaDecl {
                    selector: "+".into(),
                    arguments: vec![Literal::Integer {
                        text: "1".into(),
                        value: Some(1),
                    }],
                },
            ],
            source_span: SourceSpan::default(),
        };
        let text = disassemble_method(&method);
        let expected = "\
method Foo>>bar:
  arguments 1 temporaries 2 max-stack 3
  temps x(argument) t(temporary)
  primitive #foo module #Mod effect pure error ec
  pragma <conforms: 'F-1'>
  pragma <flag>
  pragma <+ 1>
  literals
    0 1
    1 <block>
    2 Array (global)
    3 #with:
  code
        0 pushTemporary 0                     ; x
        2 pushLiteral 0                       ; 1
        4 sendSpecial 0                       ; #+
        6 popStoreTemporary 1                 ; t
        8 pushTrue
        9 jumpIfFalse 6                       ; -> 18
       12 createBlock 1 0                     ; block 1
       15 jump 1                              ; -> 19
       18 pushNil
       19 pop
       20 pushGlobal 2                        ; Array (global)
       22 pushTemporary 1                     ; t
       24 send 3 1                            ; #with:
       27 returnMethod
  block 1 depth 1
    arguments 1 temporaries 1 max-stack 2 nlr true
    temps each(argument)
    manifest t (mutable cell, level 1, index 1); self
    literals
      0 #foo:
    code
          0 pushOuterTemporary 1 1              ; t
          3 pushTemporary 0                     ; each
          5 send 0 1                            ; #foo:
          8 popStoreOuterTemporary 1 1          ; t
         11 pushSelf
         12 returnNonLocal
";
        assert_eq!(text, expected, "\n{text}");
        assert!(
            !text.lines().any(|l| l.ends_with(' ')),
            "no trailing spaces"
        );
        let only_code = disassemble_code(&method.bytecodes, &method.literals, &method.temps);
        assert!(
            only_code.starts_with("      0 pushTemporary 0"),
            "{only_code}"
        );
        assert_eq!(only_code.lines().count(), 14);
    }

    #[test]
    fn shows_decoding_errors_and_unknown_names() {
        let method = CompiledMethod {
            selector: "x".into(),
            class_name: "Foo class".into(),
            num_args: 0,
            num_temps: 0,
            max_stack: 1,
            temps: vec![],
            literals: vec![],
            bytecodes: vec![0x01, 0x05, 0x77],
            primitive: None,
            pragmas: vec![],
            source_span: SourceSpan::default(),
        };
        let text = disassemble_method(&method);
        assert!(text.starts_with("method Foo class>>x\n"), "{text}");
        assert!(text.contains("      0 pushTemporary 5\n"), "{text}");
        assert!(text.contains("      2 <unknown opcode 0x77>\n"), "{text}");
        assert!(!text.contains("temps"), "{text}");
        let empty = CompiledBlock {
            num_args: 0,
            num_temps: 0,
            max_stack: 1,
            temps: vec![],
            literals: vec![],
            bytecodes: code(&[
                I::PushOuterTemporary { level: 5, index: 0 },
                I::PushLiteral(9),
                I::ReturnBlock,
            ]),
            manifest: CaptureManifest::default(),
            contains_lexical_nlr: false,
            home_depth: 1,
            source_span: SourceSpan::default(),
        };
        let mut method = method;
        method.literals = vec![Literal::Block(Box::new(empty))];
        let text = disassemble_method(&method);
        assert!(text.contains("    manifest (none)\n"), "{text}");
        assert!(
            text.contains("          0 pushOuterTemporary 5 0\n"),
            "{text}"
        );
        assert!(text.contains("          3 pushLiteral 9\n"), "{text}");
    }

    /// A block that says nothing of its depth but by its indentation.
    fn block_of(literals: Vec<Literal>) -> Literal {
        Literal::Block(Box::new(CompiledBlock {
            num_args: 0,
            num_temps: 0,
            max_stack: 1,
            temps: vec![],
            literals,
            bytecodes: code(&[I::PushNil, I::ReturnBlock]),
            manifest: CaptureManifest::default(),
            contains_lexical_nlr: false,
            home_depth: 1,
            source_span: SourceSpan::default(),
        }))
    }

    /// The text of a method that has `literals` within `blocks` blocks one in another.
    fn text_within(blocks: usize, mut literals: Vec<Literal>) -> String {
        for _ in 0..blocks {
            literals = vec![block_of(literals)];
        }
        disassemble_method(&CompiledMethod {
            selector: "x".into(),
            class_name: "Foo".into(),
            num_args: 0,
            num_temps: 0,
            max_stack: 1,
            temps: vec![],
            literals,
            bytecodes: code(&[I::PushSelf, I::ReturnMethod]),
            primitive: None,
            pragmas: vec![],
            source_span: SourceSpan::default(),
        })
    }

    #[test]
    fn a_line_deeper_than_forty_levels_names_its_own() {
        // The whole text of sixty blocks, by what stands before a line of a level.
        let expected = |shown: &dyn Fn(usize) -> String| {
            let mut text = String::from("method Foo>>x\n");
            let counts = "arguments 0 temporaries 0 max-stack 1";
            for level in 0..=60 {
                let inner = shown(level + 1);
                if level > 0 {
                    let _ = writeln!(text, "{}block 0 depth 1", shown(level));
                    let _ = writeln!(text, "{inner}{counts} nlr false\n{inner}manifest (none)");
                } else {
                    let _ = writeln!(text, "{inner}{counts}");
                }
                let _ = writeln!(text, "{inner}literals");
                if level < 60 {
                    let _ = writeln!(text, "{inner}  0 <block>");
                }
                let (push, answer) = match level {
                    0 => ("pushSelf", "returnMethod"),
                    _ => ("pushNil", "returnBlock"),
                };
                let _ = writeln!(
                    text,
                    "{inner}code\n{inner}      0 {push}\n{inner}      1 {answer}"
                );
            }
            text
        };
        let text = text_within(60, vec![]);
        let spaces = " ".repeat(80);
        let shown = expected(&|level| match level {
            0..=40 => "  ".repeat(level),
            _ => format!("{spaces}[{level}] "),
        });
        assert_eq!(text, shown);
        // Nothing else has a bracket at that place, so the levels can be read back.
        let mut read = String::new();
        for line in text.lines() {
            let deeper = line
                .strip_prefix(&spaces)
                .and_then(|rest| rest.strip_prefix('['));
            let (level, rest) = deeper.map_or(("0", line), |rest| rest.split_once("] ").unwrap());
            let _ = writeln!(read, "{}{rest}", "  ".repeat(level.parse().unwrap()));
        }
        assert_eq!(read, expected(&|level| "  ".repeat(level)));
    }

    /// Two methods whose texts differ in the level of one block alone, 41 and 42 for instance. A
    /// literal by hand, which is shown as a block is, makes the frames alike.
    #[test]
    fn a_block_one_level_deeper_makes_another_text() {
        let leaf = || block_of(vec![]);
        let shown_alike = || Literal::Integer {
            text: "<block>".into(),
            value: None,
        };
        // The lines without what stands before them.
        let lines = |text: &str| -> Vec<String> {
            let line = |line: &str| {
                let line = line.trim_start();
                let deeper = line
                    .strip_prefix('[')
                    .and_then(|rest| rest.split_once("] "));
                deeper
                    .map_or(line, |(_, rest)| rest.trim_start())
                    .to_string()
            };
            text.lines().map(line).collect()
        };
        for around in [1, 38, 39, 40, 41, 1000] {
            let beside = vec![block_of(vec![shown_alike(), shown_alike()]), leaf()];
            let within = vec![block_of(vec![shown_alike(), leaf()]), shown_alike()];
            let (beside, within) = (text_within(around, beside), text_within(around, within));
            assert_eq!(lines(&beside), lines(&within));
            assert_ne!(beside, within, "around {around}");
        }
    }

    /// A String or a Symbol may hold what looks like a line of a deep block. It stands within quotes,
    /// so the text is another one than that of the method which has the line.
    #[test]
    fn a_line_within_a_string_is_not_one_of_the_text() {
        // What a reader from the start finds outside the quotes: a doubled one closes and opens.
        let outside_quotes = |text: &str| -> String {
            let mut quoted = false;
            let kept = text.chars().filter(|&c| {
                quoted ^= c == '\'';
                !quoted && c != '\''
            });
            kept.collect()
        };
        let line = format!("\n{}[41] code\n", " ".repeat(80));
        let deep = text_within(41, vec![Literal::String("x".into())]);
        assert!(outside_quotes(&deep).contains(&line));
        // The line alone, with quotes around it, and all of the other's text from its literals on.
        let rest = &deep[deep.find("  literals\n").unwrap()..];
        for held in [line.clone(), format!("x'{line}'"), rest.to_string()] {
            for literal in [Literal::String(held.clone()), Literal::Symbol(held.clone())] {
                let text = text_within(0, vec![literal]);
                assert!(text.contains(&line));
                assert!(!outside_quotes(&text).contains(&line), "{text}");
                assert_ne!(text, deep);
            }
        }
    }

    /// 4,000 blocks one in another with 10,000 sends in the innermost, which made 370 MB of text.
    #[test]
    fn the_text_of_deep_blocks_grows_with_their_number() {
        let mut innermost = block_of(vec![Literal::Symbol("foo".into())]);
        if let Literal::Block(block) = &mut innermost {
            let send = I::Send {
                selector: 0,
                arity: 0,
            };
            block.bytecodes = code(&[I::PushSelf, send, I::Pop].repeat(10_000));
        }
        let text = text_within(3_999, vec![innermost]);
        assert_eq!(text.matches("block 0 depth ").count(), 4_000);
        assert_eq!(text.matches("; #foo\n").count(), 10_000);
        assert!(text.len() < 8_000_000, "{} bytes", text.len());
    }
}
