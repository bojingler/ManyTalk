//! Slice WS-LY2's proof on the repository corpus (`corpus/`): a method renumbered by the plan of a
//! changed class layout is the method that the compiler makes of the same source under that layout,
//! byte for byte, its blocks at every depth included (§28.3; `mt_bytecode::renumber`).
//!
//! Every class that declares variables gets some at random places, and its own in another order. The
//! whole corpus is then planned a second time under those headers.

use std::collections::HashMap;
use std::path::Path;

use mt_boot::{BootOptions, BootPlan, PlannedMethod};
use mt_bytecode::{CompiledMethod, Instruction, Literal, renumber};
use mt_core::reshape::{LayoutChange, SlotMap, Var};
use mt_core::{ClassIndex, Xorshift64Star};
use mt_syntax::tonel::{InstanceShape, TonelPackage, read_corpus};

/// What one comparison went through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    /// Instance methods of classes with variables, and those of them in which a number changed.
    methods: usize,
    changed: usize,
    /// Blocks of these methods, and how deep the deepest lies.
    blocks: usize,
    deepest: usize,
    /// The methods that are not the compiler's.
    differ: usize,
}

/// Each class's own variables with some added, in another order; an ephemeron's first, its key,
/// stays the first.
fn other_layouts(packages: &[TonelPackage], rng: &mut Xorshift64Star) -> Vec<TonelPackage> {
    let mut packages = packages.to_vec();
    for class in packages.iter_mut().flat_map(|p| &mut p.classes) {
        let fixed = usize::from(class.shape == InstanceShape::Ephemeron);
        let own = if class.is_value_class() {
            &mut class.fields
        } else {
            &mut class.inst_vars
        };
        if own.len() <= fixed {
            continue;
        }
        for k in (fixed + 1..own.len()).rev() {
            let other = fixed + rng.next_below((k + 1 - fixed) as u64) as usize;
            own.swap(k, other);
        }
        for n in 0..rng.next_below(3) {
            let place = fixed + rng.next_below((own.len() + 1 - fixed) as u64) as usize;
            own.insert(place, format!("ly2{}Added{n}", class.name));
        }
    }
    packages
}

/// The map of every class with variables, from the two plans' layouts.
fn maps(before: &BootPlan, after: &BootPlan) -> HashMap<String, SlotMap> {
    let index: HashMap<&str, ClassIndex> = (0u32..)
        .zip(&before.classes)
        .map(|(k, class)| (class.name.as_str(), ClassIndex::new(k).unwrap()))
        .collect();
    let layout = |plan: &BootPlan, name: &str| -> Vec<Var> {
        let mut line = Vec::new();
        let mut at = plan.class(name);
        while let Some(class) = at {
            line.push(class);
            at = class
                .superclass
                .as_deref()
                .and_then(|above| plan.class(above));
        }
        let mut vars: Vec<Var> = line
            .iter()
            .rev()
            .flat_map(|class| {
                let declarer = index[class.name.as_str()];
                class
                    .own_slots
                    .iter()
                    .map(move |slot| Var::new(declarer, slot.as_str()))
            })
            .collect();
        // The runtime's own slots of a class object come before those that `Behavior` and the classes
        // below it declare, and no header names them.
        let whole = &plan.class(name).unwrap().layout.instance;
        let runtime = whole.len() - vars.len();
        vars.splice(
            0..0,
            whole[..runtime]
                .iter()
                .map(|slot| Var::new(index["Behavior"], slot.as_str())),
        );
        assert!(runtime == 0 || whole[..runtime].iter().all(|slot| slot.starts_with('<')));
        assert!(
            vars.iter()
                .map(|v| &*v.name)
                .eq(whole.iter().map(String::as_str))
        );
        vars
    };
    before
        .classes
        .iter()
        .filter(|class| !class.layout.instance.is_empty())
        .map(|class| {
            let change = LayoutChange {
                class: index[class.name.as_str()],
                superclass: class.superclass.as_deref().map(|above| index[above]),
                ephemeron: class.shape == InstanceShape::Ephemeron,
                old: layout(before, &class.name),
                new: layout(after, &class.name),
                renamed: Vec::new(),
            };
            (class.name.clone(), SlotMap::of(change).unwrap())
        })
        .collect()
}

/// `bytecodes` and the blocks among `literals`, renumbered where they lie.
fn renumbered(
    bytecodes: &mut Vec<u8>,
    literals: &mut [Literal],
    map: &SlotMap,
    depth: usize,
    counts: &mut Counts,
) {
    let new = renumber(bytecodes, map, &mut |slot| {
        panic!("variable {slot} is neither gone nor beyond one byte")
    });
    if let Some(new) = new.unwrap() {
        *bytecodes = new;
    }
    counts.deepest = counts.deepest.max(depth);
    for literal in literals {
        if let Literal::Block(block) = literal {
            counts.blocks += 1;
            renumbered(
                &mut block.bytecodes,
                &mut block.literals,
                map,
                depth + 1,
                counts,
            );
        }
    }
}

/// The methods of `before` renumbered by `maps`, against those of `after`.
fn compare(before: &BootPlan, after: &BootPlan, maps: &HashMap<String, SlotMap>) -> Counts {
    let key = |m: &PlannedMethod| (m.class_name.clone(), m.class_side, m.selector.clone());
    let anew: HashMap<_, &CompiledMethod> =
        after.methods.iter().map(|m| (key(m), &m.method)).collect();
    assert_eq!(anew.len(), before.methods.len(), "every method compiles");
    let mut counts = Counts::default();
    for planned in &before.methods {
        let map = maps
            .get(&planned.class_name)
            .filter(|_| !planned.class_side);
        let Some(map) = map else { continue };
        counts.methods += 1;
        let mut method = planned.method.clone();
        renumbered(
            &mut method.bytecodes,
            &mut method.literals,
            map,
            0,
            &mut counts,
        );
        counts.changed += usize::from(method != planned.method);
        counts.differ += usize::from(method != *anew[&key(planned)]);
    }
    counts
}

#[test]
fn a_renumbered_method_is_the_method_compiled_anew() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !root.is_dir() {
        println!("skipped: {} is not a directory", root.display());
        return;
    }
    let packages = read_corpus(&root).unwrap_or_else(|e| panic!("{e}"));
    let options = BootOptions::default();
    let before = BootPlan::build(&packages, &options);
    assert!(before.is_ok(), "{:?}", before.errors.first());
    let mut rng = Xorshift64Star::new(0x4C59_0201);
    for round in 0..3 {
        let after = BootPlan::build(&other_layouts(&packages, &mut rng), &options);
        let maps = maps(&before, &after);
        let counts = compare(&before, &after, &maps);
        println!(
            "round {round}: {counts:?} of {} methods",
            before.methods.len()
        );
        assert_eq!(counts.differ, 0, "round {round}");
        assert!(
            counts.methods > 10_000 && counts.changed > 2_000,
            "{counts:?}"
        );
        assert!(counts.blocks > 10_000 && counts.deepest > 3, "{counts:?}");

        // The comparison sees a wrong number: with the maps of another change many differ.
        if round == 0 {
            let other = BootPlan::build(&other_layouts(&packages, &mut rng), &options);
            let wrong = compare(&before, &after, &self::maps(&before, &other));
            assert!(wrong.differ > 1_000, "{wrong:?}");
        }
    }
}

/// What the compiler writes for a receiver variable is the instructions that `renumber` knows: no
/// other instruction of the corpus has a slot number of the receiver.
#[test]
fn no_compiler_writes_an_access_by_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !root.is_dir() {
        return;
    }
    fn check(bytecodes: &[u8], literals: &[Literal]) {
        for (_, instruction) in Instruction::decode_all(bytecodes).unwrap() {
            assert_eq!(instruction.by_name(), None);
        }
        for literal in literals {
            if let Literal::Block(block) = literal {
                check(&block.bytecodes, &block.literals);
            }
        }
    }
    let plan = mt_boot::plan_corpus(&root, &BootOptions::default()).unwrap();
    for planned in &plan.methods {
        check(&planned.method.bytecodes, &planned.method.literals);
    }
}
