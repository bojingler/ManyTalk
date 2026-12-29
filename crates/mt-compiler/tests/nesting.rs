//! How deep a source may nest, for every way in which it can (`mt_syntax::nesting`): at the bound
//! nothing overflows, whatever stack the caller has, and beyond it the source is refused as any
//! other that is wrong.

use mt_compiler::bindings::analyse_method;
use mt_compiler::boundaries::{
    BoundaryContext, BoundaryKind, BoundarySpec, BoundaryTable, ReceiverKind, method_warnings,
};
use mt_compiler::class_side::free_assignments;
use mt_compiler::convert::{ConvertMode, convert_method};
use mt_compiler::plans::plan_findings;
use mt_compiler::{
    ClassContext, ClassVariable, CompileErrorKind, CompiledMethod, GlobalNames, PermissiveGlobals,
    TemporariesPolicy, compile_doit_source, compile_method, compile_method_source,
    loop_shared_temporaries,
};
use mt_syntax::ast::MethodNode;
use mt_syntax::nesting::{
    MOST_BLOCKS, MOST_LEVELS, NoStack, ORDINARY_LEVELS, OWN_STACK, on_own_stack, on_stack_of,
    without_stacks,
};
use mt_syntax::parse_method;

/// A way to nest: `open` n times, `core`, `close` n times. Each pair is as many levels of the tree
/// as `levels` says, and `blocks` says how many of them are blocks.
struct Way {
    name: &'static str,
    open: &'static str,
    core: &'static str,
    close: &'static str,
    levels: u32,
    blocks: u32,
}

const fn way(
    name: &'static str,
    [open, core, close]: [&'static str; 3],
    levels: u32,
    blocks: u32,
) -> Way {
    Way {
        name,
        open,
        core,
        close,
        levels,
        blocks,
    }
}

const WAYS: [Way; 23] = [
    way("parentheses", ["(", "1", ")"], 1, 0),
    way("operand", ["1+(", "1", ")"], 1, 0),
    way("binary chain", ["", "1", "+1"], 1, 0),
    way("unary chain", ["", "1", " abs"], 1, 0),
    way("keyword argument", ["1 max:(", "1", ")"], 1, 0),
    way("keyword receiver", ["(", "1", " max:1)"], 1, 0),
    way("cascade", ["(", "1", " abs;abs)"], 2, 0),
    way("assignment", ["a:=", "1", ""], 1, 0),
    way("brace array", ["{", "1", "}"], 1, 0),
    way("literal array", ["#(", "1", ")"], 1, 0),
    way("block", ["[", "1", "]"], 1, 1),
    way("block with an argument", ["[:x|x.", "a", "]"], 1, 1),
    way("block in a send", ["a foo:[", "1", "]"], 2, 1),
    way("ifTrue:", ["a ifTrue:[", "1", "]"], 2, 1),
    way("and:", ["a and:[", "a", "]"], 2, 1),
    way("ifNil:", ["a ifNil:[", "a", "]"], 2, 1),
    way("ifNil: receiver", ["(", "a", " ifNil:[1])"], 1, 0),
    way("loop", ["1 to:2 do:[:i|", "a", "]"], 2, 1),
    way("binding block", ["[:x|", "a", "]value:1"], 2, 1),
    way("initialiser", ["[|x:=(", "1", ")|x]"], 1, 1),
    way("initialiser block", ["[|x:=", "1", "|x]"], 1, 1),
    way("statement to fold", ["[|x|x:=", "1", ".x]"], 2, 1),
    way("boundary block", ["[", "a", "]future"], 2, 1),
];

impl Way {
    /// The method `foo` whose expression nests `times` over; all it reads is declared.
    fn method(&self, times: u32) -> String {
        let times = times as usize;
        let (open, close) = (self.open.repeat(times), self.close.repeat(times));
        format!("foo | var a | a := 0. ^ {open}{}{close}", self.core)
    }

    /// The most times it nests within the bounds. The levels around it are left over.
    fn most(&self) -> u32 {
        let by_levels = (MOST_LEVELS - 8) / self.levels;
        MOST_BLOCKS
            .checked_div(self.blocks)
            .map_or(by_levels, |by_blocks| by_levels.min(by_blocks))
    }
}

/// Every walk over the tree, as the commands and the runtime ask for them. A source may break
/// a rule or a bound of the bytecode, as any other; what is asked here is that it is answered.
fn walk_everything(source: &str) -> Result<CompiledMethod, CompileErrorKind> {
    let node = parse_method(source).unwrap_or_else(|e| panic!("{}", e.message));
    let class = ClassContext::new("T", &["ivar"], &[], false);
    let compiled = compile_method(&node, &class, &PermissiveGlobals);
    analyse_method(&node, TemporariesPolicy::Immutable).unwrap();
    free_assignments(&node).unwrap();
    let _ = loop_shared_temporaries(&node);
    for mode in [
        ConvertMode::ToClassic,
        ConvertMode::ToImmutable { initialised: true },
    ] {
        convert_method(&node, source, mode).unwrap();
    }
    if let Ok(method) = &compiled {
        plan_findings(&node, source, method).unwrap();
        warnings(&node, method).unwrap();
    }
    compiled.map_err(|error| error.kind)
}

fn warnings(node: &MethodNode, method: &CompiledMethod) -> Result<usize, NoStack> {
    let mut table = BoundaryTable::new();
    let kind = BoundaryKind::named("independent").expect("a kind");
    table.declare("future", BoundarySpec { position: 0, kind });
    let context = BoundaryContext {
        table: &table,
        receiver: ReceiverKind::of_chain(false, ["T"]),
        class_name: "T",
        instance_variables: &[],
    };
    method_warnings(node, method, &context).map(|found| found.len())
}

/// Runs `work` on a thread with a stack of `bytes`.
fn on_a_stack_of<T: Send + 'static>(bytes: usize, work: impl FnOnce() -> T + Send + 'static) -> T {
    let thread = std::thread::Builder::new().stack_size(bytes);
    thread.spawn(work).unwrap().join().unwrap()
}

/// Half of the own stack is enough for every walk at the bound.
#[test]
fn every_way_of_nesting_holds_at_the_bound() {
    for way in &WAYS {
        let source = way.method(way.most());
        let compiled = on_stack_of(OWN_STACK / 2, || walk_everything(&source).map(drop)).unwrap();
        // The bytecode has bounds of its own: how far a jump leads, how many slots a scope has.
        let within = matches!(compiled, Ok(()) | Err(CompileErrorKind::Limit));
        assert!(within, "{}: {compiled:?}", way.name);
    }
}

/// What a caller needs at least: the stack that a tree of [`ORDINARY_LEVELS`] takes, with something left of it.
/// Every thread that compiles has more, the least of them the main thread's 1 MiB on Windows.
const LITTLE_STACK: usize = if cfg!(debug_assertions) {
    1 << 20
} else {
    384 << 10
};

/// A source at the bound asks no more of its caller than an ordinary one.
#[test]
fn a_caller_with_little_stack_compiles_at_the_bound() {
    for way in &WAYS {
        let source = way.method(way.most());
        on_a_stack_of(LITTLE_STACK, move || walk_everything(&source).map(drop)).ok();
    }
}

/// What is walked on the caller's stack takes little of it.
#[test]
fn an_ordinary_tree_takes_little_stack() {
    for way in &WAYS {
        let source = way.method((ORDINARY_LEVELS - 8) / way.levels);
        let levels = parse_method(&source).unwrap().levels;
        assert!(levels <= ORDINARY_LEVELS, "{}: {levels}", way.name);
        on_a_stack_of(LITTLE_STACK, move || walk_everything(&source).map(drop)).unwrap();
    }
}

#[test]
fn a_source_beyond_the_bound_is_refused() {
    let class = ClassContext::new("T", &[], &[], false);
    for way in &WAYS {
        let source = way.method(way.most() + 16);
        let error = compile_method_source(&source, &class, &PermissiveGlobals).unwrap_err();
        assert_eq!(error.kind, CompileErrorKind::Syntax, "{}", way.name);
        let bound = if way.blocks > 0 {
            format!("nested too deep: more than {MOST_BLOCKS} blocks")
        } else {
            format!("nested too deep: more than {MOST_LEVELS} levels")
        };
        assert_eq!(error.message, bound, "{}", way.name);
        assert!(error.span.start < source.len(), "{}", way.name);
        // Far beyond it is no different, and a source that is not closed ends where it is too deep.
        let open = way.method(1_000_000);
        let open = &open[..open.len() / 2];
        if !way.open.is_empty() {
            let error = compile_doit_source(&open[4..], &class, &PermissiveGlobals).unwrap_err();
            assert_eq!(error.message, bound, "{}", way.name);
        }
    }
}

/// A thread that the system does not give is the reason that is said, and no walk answers as if it
/// had found nothing.
#[test]
fn a_stack_that_the_system_does_not_give_is_said() {
    let source = format!("foo ^ {}1{}", "[".repeat(200), "]".repeat(200));
    let reason = "the system gives no thread with a stack for a source that nests this deep";
    let error = without_stacks(|| parse_method(&source)).unwrap_err();
    assert_eq!(error.message, reason);
    assert!(error.span.start < source.len());
    assert_eq!(NoStack.to_string(), reason);

    let node = parse_method(&source).unwrap();
    let class = ClassContext::new("T", &[], &[], false);
    let method = compile_method(&node, &class, &PermissiveGlobals).unwrap();
    without_stacks(|| {
        let error = compile_method(&node, &class, &PermissiveGlobals).unwrap_err();
        assert_eq!(error.kind, CompileErrorKind::Limit);
        assert_eq!(error.message, reason);
        assert_eq!(
            analyse_method(&node, TemporariesPolicy::Immutable).unwrap_err(),
            NoStack
        );
        assert_eq!(free_assignments(&node), Err(NoStack));
        assert_eq!(plan_findings(&node, &source, &method), Err(NoStack));
        assert_eq!(
            convert_method(&node, &source, ConvertMode::ToClassic).unwrap_err(),
            NoStack
        );
        assert_eq!(warnings(&node, &method), Err(NoStack));
    });
    assert_eq!(warnings(&node, &method), Ok(0));
}

/// The exact bounds: the tree of `1 abs … abs` has one level more than sends.
#[test]
fn the_bounds_are_exact() {
    let chain = |sends: u32| format!("foo ^ 1{}", " abs".repeat(sends as usize));
    let node = parse_method(&chain(MOST_LEVELS - 1)).unwrap();
    assert_eq!(node.levels, MOST_LEVELS);
    assert!(parse_method(&chain(MOST_LEVELS)).is_err());
    let blocks = |n: u32| {
        let n = n as usize;
        format!("foo ^ {}1{}", "[".repeat(n), "]".repeat(n))
    };
    assert_eq!(
        parse_method(&blocks(MOST_BLOCKS)).unwrap().levels,
        MOST_BLOCKS + 1
    );
    assert!(parse_method(&blocks(MOST_BLOCKS + 1)).is_err());
    // Parentheses make no node, but the parser descends for them.
    let parens = |n: u32| {
        let n = n as usize;
        format!("foo ^ {}1{}", "(".repeat(n), ")".repeat(n))
    };
    assert_eq!(parse_method(&parens(MOST_LEVELS - 1)).unwrap().levels, 1);
    assert!(parse_method(&parens(MOST_LEVELS)).is_err());
}

/// The answer does not depend on where the tree was compiled: with a name of every kind in it, a
/// source just below and one just above the ordinary bound differ in their length alone.
#[test]
fn a_deep_method_compiles_as_on_any_stack() {
    let shared = ClassVariable {
        name: "Shared".into(),
        declaring_class: "T".into(),
        form: Default::default(),
    };
    let mut class = ClassContext::new("T", &["ivar"], &[], false);
    class.class_variables.push(shared);
    let mut globals = GlobalNames::new(["Transcript", "Unused"]);
    globals.declare_primitive("fast", mt_bytecode::EffectCategory::Pure);
    let source = |links: usize| {
        let chain =
            " , Transcript , Shared , ivar , a , b , [ :c | c , a , Transcript ]".repeat(links);
        format!("foo: a <primitive: #fast> <note: #(1 (2))> | b := Transcript | ^ self{chain}")
    };
    for links in [2, 200, 2000] {
        let source = source(links);
        let here = compile_method_source(&source, &class, &globals).unwrap();
        let there = on_own_stack(|| compile_method_source(&source, &class, &globals)).unwrap();
        assert_eq!(here, there.unwrap());
        assert_eq!(here.blocks().len(), links);
        let primitive = here.primitive.as_ref().unwrap();
        assert_eq!(primitive.effect, mt_bytecode::EffectCategory::Pure);
    }
    let undeclared = source(2000).replacen("ivar", "Elsewhere", 1);
    let error = compile_method_source(&undeclared, &class, &globals).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::UndeclaredVariable);
    assert_eq!(error.message, "undeclared variable Elsewhere");
}

/// The analyses see a deep tree whole.
#[test]
fn analyses_reach_the_innermost_level() {
    let way = |inner: &str| {
        let n = 1000;
        format!(
            "foo | var a | a := 1. ^ {}{inner}{}",
            "[".repeat(n),
            "]".repeat(n)
        )
    };
    let source = way("free := 1. [ a ] future");
    let node = parse_method(&source).unwrap();
    let class = ClassContext::new("T", &["free"], &[], false);
    let method = compile_method(&node, &class, &PermissiveGlobals).unwrap();
    let free = free_assignments(&node).unwrap();
    let free: Vec<_> = free.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(free, ["free"]);
    assert_eq!(warnings(&node, &method), Ok(1));
    let node = parse_method(&way("| t | t := 1. t")).unwrap();
    assert_eq!(
        analyse_method(&node, TemporariesPolicy::Immutable)
            .unwrap()
            .temporaries
            .len(),
        2
    );
}
