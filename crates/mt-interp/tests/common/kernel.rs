//! The kernel methods of the mini image, hand-assembled after the corpus sources
//! (`corpus/Kernel-*`): enough of `Object`, `Behavior`, `BlockClosure`, `Exception`, the numbers,
//! text, contexts, processes and ownership for the interpreter tests. Fallback bodies of
//! primitives answer a Symbol naming the failure so tests can see a primitive fail.

use mt_bytecode::SpecialSelector as S;

use super::*;

fn fails(
    class: &str,
    selector: &str,
    args: &[&str],
    primitive: &str,
    marker: &str,
) -> CompiledMethod {
    prim_method(
        class,
        selector,
        args,
        &[],
        vec![sym(marker)],
        &[pl(0), ret()],
        primitive,
    )
}

fn ivar(class: &str, selector: &str, index: u16) -> CompiledMethod {
    method(class, selector, &[], &[], vec![], &[prv(index), ret()])
}

fn ivar_set(class: &str, selector: &str, index: u16) -> CompiledMethod {
    method(
        class,
        selector,
        &["v"],
        &[],
        vec![],
        &[pt(0), psrv(index), ps(), ret()],
    )
}

fn constant(class: &str, selector: &str, literal: Literal) -> CompiledMethod {
    method(class, selector, &[], &[], vec![literal], &[pl(0), ret()])
}

pub fn install_kernel(w: &mut World) {
    object(w);
    behavior(w);
    booleans(w);
    numbers(w);
    text(w);
    blocks(w);
    exceptions(w);
    processes(w);
    contexts(w);
    ownership(w);
    system(w);
    dictionary(w);
    values(w);
    scripts(w);
    floats(w);
    builders(w);
    registration(w);
    callables(w);
}

fn floats(w: &mut World) {
    let c = "Float";
    // Arithmetic and comparison with a non-Float argument coerce the argument, as the corpus
    // does through adaptToFloat:andSend:.
    for (s, prim) in [
        ("+", "floatArithmetic"),
        ("-", "floatArithmetic"),
        ("*", "floatArithmetic"),
        ("/", "floatArithmetic"),
        ("<", "floatCompare"),
        (">", "floatCompare"),
        ("<=", "floatCompare"),
        (">=", "floatCompare"),
    ] {
        w.install(
            c,
            false,
            &prim_method(
                c,
                s,
                &["n"],
                &[],
                vec![sym(s), sym("asFloat")],
                &[ps(), pt(0), send(1, 0), send(0, 1), ret()],
                prim,
            ),
        );
    }
    w.install(
        c,
        false,
        &fails(c, "ieeeEquals:", &["n"], "floatCompare", "ieeeEqualsFailed"),
    );
    for s in ["sqrt", "exp", "ln", "sin", "cos", "arcTan"] {
        w.install(
            c,
            false,
            &fails(c, s, &[], "floatFunction", "functionFailed"),
        );
    }
    w.install(
        c,
        false,
        &fails(c, "truncated", &[], "floatTruncated", "truncateFailed"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "shortestPrintString",
            &[],
            "floatPrintString",
            "printFailed",
        ),
    );
    w.install(
        c,
        false,
        &method(c, "asFloat", &[], &[], vec![], &[ps(), ret()]),
    );
    w.install(
        "Integer",
        false,
        &fails("Integer", "asFloat", &[], "integerAsFloat", "asFloatFailed"),
    );
}

fn builders(w: &mut World) {
    let c = "StringBuilder";
    w.install(
        c,
        true,
        &method(
            "StringBuilder class",
            "new",
            &[],
            &[],
            vec![sym("basicNew"), sym("initialize")],
            &[ps(), send(0, 0), send(1, 0), ret()],
        ),
    );
    // initialize  buffer := ByteBuffer basicNew: 4. byteCount := 0. characterCount := 0
    w.install(
        c,
        false,
        &method(
            c,
            "initialize",
            &[],
            &[],
            vec![glob("ByteBuffer"), int(4), sym("basicNew:"), int(0)],
            &[
                pg(0),
                pl(1),
                send(2, 1),
                psrv(0),
                pl(3),
                psrv(1),
                pl(3),
                psrv(2),
                ps(),
                ret(),
            ],
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "nextPut:",
            &["c"],
            "stringBuilderNextPut",
            "notACharacter",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "nextPutAll:",
            &["s"],
            "stringBuilderNextPutAll",
            "notAString",
        ),
    );
    // contents ^ buffer decodeUtf8From: 1 to: byteCount
    w.install(
        c,
        false,
        &method(
            c,
            "contents",
            &[],
            &[],
            vec![int(1), sym("decodeUtf8From:to:")],
            &[prv(0), pl(0), prv(1), send(1, 2), ret()],
        ),
    );
    w.install(c, false, &ivar(c, "size", 2));
    w.install(c, false, &ivar(c, "byteCount", 1));
    w.install(c, false, &ivar(c, "buffer", 0));
    w.install(
        "ByteBuffer",
        false,
        &fails(
            "ByteBuffer",
            "byteArrayFrom:to:",
            &["a", "b"],
            "byteBufferAsByteArray",
            "outOfBounds",
        ),
    );
    w.install(
        "ByteBuffer",
        false,
        &fails(
            "ByteBuffer",
            "decodeUtf8From:to:",
            &["a", "b"],
            "bytesDecodeUtf8",
            "outOfBounds",
        ),
    );
    w.install(
        "Object",
        false,
        &fails(
            "Object",
            "basicResize:",
            &["n"],
            "basicResize",
            "resizeFailed",
        ),
    );
}

fn registration(w: &mut World) {
    let c = "RegionControl";
    w.install(
        c,
        false,
        &fails(
            c,
            "registerSubregionContaining:",
            &["m"],
            "regionRegisterSubregion",
            "invalidFootprint",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "registerRangeOf:from:length:",
            &["o", "f", "n"],
            "regionRegisterRange",
            "invalidFootprint",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "registerDisjointRanges:",
            &["s"],
            "regionRegisterDisjointRanges",
            "invalidFootprint",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "unregister:",
            &["d"],
            "regionUnregister",
            "invalidFootprint",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "registeredFootprints",
            &[],
            "regionRegisteredFootprints",
            "notOwner",
        ),
    );
    let o = "OwnedRegion";
    w.install(
        o,
        false,
        &method(
            o,
            "registerRangeOf:from:length:",
            &["x", "f", "n"],
            &[],
            vec![sym("registerRangeOf:from:length:")],
            &[prv(1), pt(0), pt(1), pt(2), send(0, 3), ret()],
        ),
    );
    w.install(
        o,
        false,
        &method(
            o,
            "registerDisjointRanges:",
            &["s"],
            &[],
            vec![sym("registerDisjointRanges:")],
            &[prv(1), pt(0), send(0, 1), ret()],
        ),
    );
    w.install(
        o,
        false,
        &method(
            o,
            "registerSubregionContaining:",
            &["m"],
            &[],
            vec![sym("registerSubregionContaining:")],
            &[prv(1), pt(0), send(0, 1), ret()],
        ),
    );
    w.install(
        o,
        false,
        &method(
            o,
            "unregister:",
            &["d"],
            &[],
            vec![sym("unregister:")],
            &[prv(1), pt(0), send(0, 1), ret()],
        ),
    );
    w.install(
        o,
        false,
        &method(
            o,
            "registeredFootprints",
            &[],
            &[],
            vec![sym("registeredFootprints")],
            &[prv(1), send(0, 0), ret()],
        ),
    );
    let f = "FootprintDescriptor";
    w.install(
        f,
        true,
        &fails(
            "FootprintDescriptor class",
            "unionOf:",
            &["a"],
            "footprintUnion",
            "unionFailed",
        ),
    );
    for (i, name) in ["kind", "region", "target", "first", "length", "parts"]
        .iter()
        .enumerate()
    {
        w.install(f, false, &ivar(f, name, i as u16));
    }
    w.install(
        f,
        false,
        &fails(f, "isValid", &[], "footprintIsValid", "isValidFailed"),
    );
    w.install(
        f,
        false,
        &method(
            f,
            "isRange",
            &[],
            &[],
            vec![sym("range")],
            &[prv(0), pl(0), sp(S::Identical), ret()],
        ),
    );
}

fn callables(w: &mut World) {
    let c = "BlockClosure";
    // The primitive signals InvalidCapture itself, naming the refused capture (slice A13); the
    // fallback answers the marker only for a receiver that is not a block.
    w.install(
        c,
        false,
        &fails(
            c,
            "privateSafeCallableUnder:",
            &["names"],
            "safeCallableCreate",
            "invalidCapture",
        ),
    );
    // asSafeCallableSnapshotting: names
    //     ^ [ self privateSafeCallableUnder: names ] on: InvalidCapture do: [ :e | #invalidCapture ]
    w.install(
        c,
        false,
        &method(
            c,
            "asSafeCallableSnapshotting:",
            &["names"],
            &[],
            vec![
                block(
                    &[],
                    &[],
                    vec![sym("privateSafeCallableUnder:")],
                    &[ps(), pot(1, 0), send(0, 1), retb()],
                ),
                glob("InvalidCapture"),
                block(&["e"], &[], vec![sym("invalidCapture")], &[pl(0), retb()]),
                sym("on:do:"),
            ],
            &[blk(0), pg(1), blk(2), send(3, 2), ret()],
        ),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "asSafeCallable",
            &[],
            &[],
            vec![arr(vec![]), sym("asSafeCallableSnapshotting:")],
            &[ps(), pl(0), send(1, 1), ret()],
        ),
    );
    w.install(
        "SafeCallable",
        false,
        &fails(
            "SafeCallable",
            "captureNames",
            &[],
            "safeCallableCaptureNames",
            "captureNamesFailed",
        ),
    );
    w.install(
        "Process",
        false,
        &fails("Process", "priority", &[], "processPriority", "noAuthority"),
    );
    w.install(
        "Pt",
        true,
        &fails(
            "Pt class",
            "fromFields:",
            &["a"],
            "valueFromFields",
            "constructionFailed",
        ),
    );
    w.install(
        "ValueClass",
        true,
        &fails(
            "ValueClass class",
            "named:fields:equalityKey:constraints:",
            &["n", "f", "k", "c"],
            "valueClassDeclare",
            "invalidDeclaration",
        ),
    );
}

fn object(w: &mut World) {
    let c = "Object";
    w.install(
        c,
        false,
        &fails(c, "==", &["o"], "identityEqual", "identityEqualFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "=", &["o"], "semanticEqual", "semanticEqualFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "hash", &[], "semanticHash", "hashFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "identityHash", &[], "identityHash", "hashFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "class", &[], "objectClass", "classFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "isReadOnly", &[], "objectIsReadOnly", "readOnlyFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "shallowCopy", &[], "shallowCopy", "copyFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "complete", &[], "valueComplete", "completeFailed"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "isCompleted",
            &[],
            "valueIsCompleted",
            "isCompletedFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(c, "basicSize", &[], "basicSize", "basicSizeFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "instVarAt:", &["i"], "instVarAt", "outOfBounds"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "instVarAt:put:",
            &["i", "v"],
            "instVarAtPut",
            "outOfBounds",
        ),
    );
    w.install(
        c,
        false,
        &fails(c, "basicAt:", &["i"], "basicAt", "outOfBounds"),
    );
    w.install(
        c,
        false,
        &fails(c, "basicAt:put:", &["i", "v"], "basicAtPut", "outOfBounds"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "perform:withArguments:",
            &["s", "a"],
            "performWithArguments",
            "performFailed",
        ),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "~=",
            &["o"],
            &[],
            vec![sym("not")],
            &[ps(), pt(0), sp(S::Equal), send(0, 0), ret()],
        ),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "~~",
            &["o"],
            &[],
            vec![sym("not")],
            &[ps(), pt(0), sp(S::Identical), send(0, 0), ret()],
        ),
    );
    w.install(
        c,
        false,
        &method(c, "yourself", &[], &[], vec![], &[ps(), ret()]),
    );
    w.install(
        c,
        false,
        &method(c, "isNil", &[], &[], vec![], &[pfalse(), ret()]),
    );
    w.install(
        c,
        false,
        &method(c, "notNil", &[], &[], vec![], &[ptrue(), ret()]),
    );
    w.install(
        c,
        false,
        &method(c, "isInteger", &[], &[], vec![], &[pfalse(), ret()]),
    );
    w.install(
        c,
        false,
        &constant(c, "primitiveFailed", sym("primitiveFailed")),
    );
    w.install(c, false, &constant(c, "mustBeBoolean", sym("notBoolean")));
    // isKindOf: aClass | c | c := self class. [c isNil] whileFalse: [c == aClass ifTrue: [^ true]. c := c superclass]. ^ false
    w.install(
        c,
        false,
        &method(
            c,
            "isKindOf:",
            &["aClass"],
            &["c"],
            vec![sym("class"), sym("superclass")],
            &[
                ps(),
                send(0, 0),
                pst(1),
                label("loop"),
                pt(1),
                pnil(),
                sp(S::Identical),
                jt("end"),
                pt(1),
                pt(0),
                sp(S::Identical),
                jf("next"),
                ptrue(),
                ret(),
                label("next"),
                pt(1),
                send(1, 0),
                pst(1),
                jb("loop"),
                label("end"),
                pfalse(),
                ret(),
            ],
        ),
    );
    // perform: aSymbol ^ self perform: aSymbol withArguments: #()
    w.install(
        c,
        false,
        &method(
            c,
            "perform:",
            &["s"],
            &[],
            vec![arr(vec![]), sym("perform:withArguments:")],
            &[ps(), pt(0), pl(0), send(1, 2), ret()],
        ),
    );
    // perform: aSymbol with: anObject | a | a := Array basicNew: 1. a basicAt: 1 put: anObject. ^ self perform: aSymbol withArguments: a
    w.install(
        c,
        false,
        &method(
            c,
            "perform:with:",
            &["s", "o"],
            &["a"],
            vec![
                glob("Array"),
                int(1),
                sym("basicNew:"),
                sym("basicAt:put:"),
                sym("perform:withArguments:"),
            ],
            &[
                pg(0),
                pl(1),
                send(2, 1),
                pst(2),
                pt(2),
                pl(1),
                pt(1),
                send(3, 2),
                pop(),
                ps(),
                pt(0),
                pt(2),
                send(4, 2),
                ret(),
            ],
        ),
    );
    // doesNotUnderstand: aMessage | e | e := MessageNotUnderstood basicNew. e message: aMessage. e receiver: self. ^ e signal
    w.install(
        c,
        false,
        &method(
            c,
            "doesNotUnderstand:",
            &["m"],
            &["e"],
            vec![
                glob("MessageNotUnderstood"),
                sym("basicNew"),
                sym("message:"),
                sym("receiver:"),
                sym("signal"),
            ],
            &[
                pg(0),
                send(1, 0),
                pst(1),
                pt(1),
                pt(0),
                send(2, 1),
                pop(),
                pt(1),
                ps(),
                send(3, 1),
                pop(),
                pt(1),
                send(4, 0),
                ret(),
            ],
        ),
    );
    // error: aString ^ Error basicNew signal: aString
    w.install(
        c,
        false,
        &method(
            c,
            "error:",
            &["s"],
            &[],
            vec![glob("Error"), sym("basicNew"), sym("signal:")],
            &[pg(0), send(1, 0), pt(0), send(2, 1), ret()],
        ),
    );
    w.install(
        "UndefinedObject",
        false,
        &method(
            "UndefinedObject",
            "isNil",
            &[],
            &[],
            vec![],
            &[ptrue(), ret()],
        ),
    );
    w.install(
        "UndefinedObject",
        false,
        &method(
            "UndefinedObject",
            "notNil",
            &[],
            &[],
            vec![],
            &[pfalse(), ret()],
        ),
    );
}

fn behavior(w: &mut World) {
    let c = "Behavior";
    w.install(
        c,
        false,
        &fails(c, "basicNew", &[], "basicNew", "cannotInstantiate"),
    );
    w.install(
        c,
        false,
        &fails(c, "basicNew:", &["n"], "basicNewSize", "cannotInstantiate"),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "new",
            &[],
            &[],
            vec![sym("basicNew")],
            &[ps(), send(0, 0), ret()],
        ),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "new:",
            &["n"],
            &[],
            vec![sym("basicNew:")],
            &[ps(), pt(0), send(0, 1), ret()],
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "superclass",
            &[],
            "behaviorSuperclass",
            "superclassFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(c, "name", &[], "behaviorName", "nameFailed"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "instanceVariableNames",
            &[],
            "behaviorInstVarNames",
            "ivarsFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "subclasses",
            &[],
            "behaviorSubclasses",
            "subclassesFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "methodDictionary",
            &[],
            "behaviorMethodDictionary",
            "noDictionary",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "primMethodAt:",
            &["s"],
            "behaviorMethodAt",
            "methodAtFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "addSelector:withMethod:",
            &["s", "m"],
            "behaviorInstallMethod",
            "installFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "removeSelector:",
            &["s"],
            "behaviorRemoveSelector",
            "removeFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "isAbstract",
            &[],
            "behaviorIsAbstract",
            "isAbstractFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(c, "category", &[], "behaviorCategory", "categoryFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "comment", &[], "behaviorComment", "commentFailed"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "classVariableNames",
            &[],
            "classVariableNames",
            "classVarsFailed",
        ),
    );
    w.install(
        "Metaclass",
        false,
        &fails(
            "Metaclass",
            "soleInstance",
            &[],
            "metaclassSoleInstance",
            "soleInstanceFailed",
        ),
    );
    // inheritsFrom: aClass | c | c := self superclass. [c isNil] whileFalse: [c == aClass ifTrue: [^ true]. c := c superclass]. ^ false
    w.install(
        c,
        false,
        &method(
            c,
            "inheritsFrom:",
            &["aClass"],
            &["c"],
            vec![sym("superclass")],
            &[
                ps(),
                send(0, 0),
                pst(1),
                label("loop"),
                pt(1),
                pnil(),
                sp(S::Identical),
                jt("end"),
                pt(1),
                pt(0),
                sp(S::Identical),
                jf("next"),
                ptrue(),
                ret(),
                label("next"),
                pt(1),
                send(0, 0),
                pst(1),
                jb("loop"),
                label("end"),
                pfalse(),
                ret(),
            ],
        ),
    );
}

fn booleans(w: &mut World) {
    w.install(
        "True",
        false,
        &method("True", "not", &[], &[], vec![], &[pfalse(), ret()]),
    );
    w.install(
        "False",
        false,
        &method("False", "not", &[], &[], vec![], &[ptrue(), ret()]),
    );
    w.install(
        "True",
        false,
        &method("True", "&", &["b"], &[], vec![], &[pt(0), ret()]),
    );
    w.install(
        "False",
        false,
        &method("False", "&", &["b"], &[], vec![], &[pfalse(), ret()]),
    );
}

fn numbers(w: &mut World) {
    let c = "Integer";
    for s in [
        "+",
        "-",
        "*",
        "quo:",
        "rem:",
        "bitAnd:",
        "bitOr:",
        "bitXor:",
        "bitShift:",
    ] {
        w.install(
            c,
            false,
            &fails(c, s, &["n"], "integerArithmetic", "arithmeticFailed"),
        );
    }
    // // and \\ fail into ZeroDivide basicNew signal (the corpus signals ZeroDivide dividend: self).
    for s in ["//", "\\\\"] {
        w.install(
            c,
            false,
            &prim_method(
                c,
                s,
                &["n"],
                &[],
                vec![glob("ZeroDivide"), sym("basicNew"), sym("signal")],
                &[pg(0), send(1, 0), send(2, 0), ret()],
                "integerArithmetic",
            ),
        );
    }
    for s in ["<", ">", "<=", ">="] {
        w.install(
            c,
            false,
            &fails(c, s, &["n"], "integerCompare", "compareFailed"),
        );
    }
    w.install(
        c,
        false,
        &method(
            c,
            "/",
            &["n"],
            &[],
            vec![sym("inexactDivision")],
            &[pl(0), ret()],
        ),
    );
    w.install(
        c,
        false,
        &method(c, "isInteger", &[], &[], vec![], &[ptrue(), ret()]),
    );
    w.install(
        "SmallInteger",
        true,
        &fails(
            "SmallInteger class",
            "maxVal",
            &[],
            "smallIntegerMaxVal",
            "maxValFailed",
        ),
    );
    w.install(
        "Character",
        true,
        &fails(
            "Character class",
            "value:",
            &["n"],
            "characterFromCodePoint",
            "notACodePoint",
        ),
    );
    w.install(
        "Character",
        false,
        &fails(
            "Character",
            "codePoint",
            &[],
            "characterCodePoint",
            "codePointFailed",
        ),
    );
}

fn text(w: &mut World) {
    w.install(
        "String",
        false,
        &fails("String", "at:", &["i"], "stringAt", "outOfBounds"),
    );
    w.install(
        "String",
        false,
        &fails("String", "size", &[], "stringSize", "sizeFailed"),
    );
    w.install(
        "String",
        false,
        &fails(
            "String",
            "asSymbol",
            &[],
            "stringAsSymbol",
            "asSymbolFailed",
        ),
    );
    w.install(
        "String",
        false,
        &fails(
            "String",
            "asByteArray",
            &[],
            "stringEncodeUtf8",
            "encodeFailed",
        ),
    );
    w.install(
        "Symbol",
        false,
        &fails(
            "Symbol",
            "asString",
            &[],
            "symbolAsString",
            "asStringFailed",
        ),
    );
    w.install(
        "ByteArray",
        false,
        &fails(
            "ByteArray",
            "decodeUtf8From:to:",
            &["a", "b"],
            "bytesDecodeUtf8",
            "outOfBounds",
        ),
    );
}

fn blocks(w: &mut World) {
    let c = "BlockClosure";
    w.install(
        c,
        false,
        &fails(c, "value", &[], "blockValue", "wrongArity"),
    );
    w.install(
        c,
        false,
        &fails(c, "value:", &["a"], "blockValue", "wrongArity"),
    );
    w.install(
        c,
        false,
        &fails(c, "value:value:", &["a", "b"], "blockValue", "wrongArity"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "value:value:value:",
            &["a", "b", "c"],
            "blockValue",
            "wrongArity",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "value:value:value:value:",
            &["a", "b", "c", "d"],
            "blockValue",
            "wrongArity",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "valueWithArguments:",
            &["a"],
            "blockValueWithArguments",
            "wrongArity",
        ),
    );
    w.install(
        c,
        false,
        &fails(c, "numArgs", &[], "blockNumArgs", "numArgsFailed"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "compiledBlock",
            &[],
            "blockCompiledBlock",
            "compiledBlockFailed",
        ),
    );
    // on: exceptionSelector do: handlerBlock <handlerMarker> ^ self value
    w.install(
        c,
        false,
        &prim_method(
            c,
            "on:do:",
            &["sel", "handler"],
            &[],
            vec![sym("value")],
            &[ps(), send(0, 0), ret()],
            "handlerMarker",
        ),
    );
    // ensure: aBlock <unwindMarker> | r | r := self value. aBlock value. ^ r
    w.install(
        c,
        false,
        &prim_method(
            c,
            "ensure:",
            &["aBlock"],
            &["r"],
            vec![sym("value")],
            &[
                ps(),
                send(0, 0),
                pst(1),
                pt(0),
                send(0, 0),
                pop(),
                pt(1),
                ret(),
            ],
            "unwindMarker",
        ),
    );
    // ifCurtailed: aBlock <unwindMarker> ^ self value
    w.install(
        c,
        false,
        &prim_method(
            c,
            "ifCurtailed:",
            &["aBlock"],
            &[],
            vec![sym("value")],
            &[ps(), send(0, 0), ret()],
            "unwindMarker",
        ),
    );
    // cull: anObject   self numArgs = 0 ifTrue: [^ self value]. ^ self value: anObject
    w.install(
        c,
        false,
        &method(
            c,
            "cull:",
            &["o"],
            &[],
            vec![int(0), sym("numArgs"), sym("value"), sym("value:")],
            &[
                ps(),
                send(1, 0),
                pl(0),
                sp(S::Equal),
                jf("one"),
                ps(),
                send(2, 0),
                ret(),
                label("one"),
                ps(),
                pt(0),
                send(3, 1),
                ret(),
            ],
        ),
    );
    w.install(
        "CompiledMethod",
        false,
        &fails(
            "CompiledMethod",
            "selector",
            &[],
            "methodSelector",
            "selectorFailed",
        ),
    );
    w.install(
        "CompiledMethod",
        false,
        &fails(
            "CompiledMethod",
            "numArgs",
            &[],
            "methodNumArgs",
            "numArgsFailed",
        ),
    );
    w.install(
        "CompiledMethod",
        false,
        &fails(
            "CompiledMethod",
            "methodClass",
            &[],
            "methodClass",
            "methodClassFailed",
        ),
    );
    w.install(
        "CompiledMethod",
        false,
        &fails(
            "CompiledMethod",
            "pragmas",
            &[],
            "methodPragmas",
            "pragmasFailed",
        ),
    );
    w.install(
        "CompiledBlock",
        false,
        &fails(
            "CompiledBlock",
            "numArgs",
            &[],
            "compiledBlockNumArgs",
            "numArgsFailed",
        ),
    );
    w.install(
        "CompiledBlock",
        false,
        &fails(
            "CompiledBlock",
            "method",
            &[],
            "compiledBlockMethod",
            "methodFailed",
        ),
    );
    w.install(
        "SafeCallable",
        false,
        &fails(
            "SafeCallable",
            "value",
            &[],
            "safeCallableValue",
            "wrongArity",
        ),
    );
    w.install(
        "SafeCallable",
        false,
        &fails(
            "SafeCallable",
            "value:",
            &["a"],
            "safeCallableValue",
            "wrongArity",
        ),
    );
    w.install(
        "SafeCallable",
        false,
        &fails(
            "SafeCallable",
            "valueWithArguments:",
            &["a"],
            "safeCallableValueWithArguments",
            "wrongArity",
        ),
    );
    w.install(
        "SafeCallable",
        false,
        &fails(
            "SafeCallable",
            "numArgs",
            &[],
            "safeCallableNumArgs",
            "numArgsFailed",
        ),
    );
}

fn exceptions(w: &mut World) {
    let c = "Exception";
    w.install(
        c,
        true,
        &method(
            "Exception class",
            "new",
            &[],
            &[],
            vec![sym("basicNew")],
            &[ps(), send(0, 0), ret()],
        ),
    );
    w.install(
        c,
        true,
        &method(
            "Exception class",
            "signal",
            &[],
            &[],
            vec![sym("new"), sym("signal")],
            &[ps(), send(0, 0), send(1, 0), ret()],
        ),
    );
    w.install(
        c,
        true,
        &method(
            "Exception class",
            "signal:",
            &["s"],
            &[],
            vec![sym("new"), sym("signal:")],
            &[ps(), send(0, 0), pt(0), send(1, 1), ret()],
        ),
    );
    // handles: anException | c | c := anException class. [c isNil] whileFalse: [c == self ifTrue: [^ true]. c := c superclass]. ^ false
    w.install(
        c,
        true,
        &method(
            "Exception class",
            "handles:",
            &["ex"],
            &["c"],
            vec![sym("class"), sym("superclass")],
            &[
                pt(0),
                send(0, 0),
                pst(1),
                label("loop"),
                pt(1),
                pnil(),
                sp(S::Identical),
                jt("end"),
                pt(1),
                ps(),
                sp(S::Identical),
                jf("next"),
                ptrue(),
                ret(),
                label("next"),
                pt(1),
                send(1, 0),
                pst(1),
                jb("loop"),
                label("end"),
                pfalse(),
                ret(),
            ],
        ),
    );
    // signal <exceptionSignal> ^ self defaultAction
    w.install(
        c,
        false,
        &prim_method(
            c,
            "signal",
            &[],
            &[],
            vec![sym("defaultAction")],
            &[ps(), send(0, 0), ret()],
            "exceptionSignal",
        ),
    );
    // signal: aString   messageText := aString. ^ self signal
    w.install(
        c,
        false,
        &method(
            c,
            "signal:",
            &["s"],
            &[],
            vec![sym("signal")],
            &[pt(0), psrv(0), ps(), send(0, 0), ret()],
        ),
    );
    w.install(c, false, &ivar(c, "messageText", 0));
    w.install(c, false, &ivar_set(c, "messageText:", 0));
    w.install(c, false, &ivar(c, "signalContext", 1));
    w.install(
        c,
        false,
        &fails(c, "return:", &["v"], "exceptionReturn", "noActiveHandler"),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "return",
            &[],
            &[],
            vec![sym("return:")],
            &[ps(), pnil(), send(0, 1), ret()],
        ),
    );
    w.install(
        c,
        false,
        &fails(c, "retry", &[], "exceptionRetry", "noActiveHandler"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "retryUsing:",
            &["b"],
            "exceptionRetryUsing",
            "noActiveHandler",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "primResume:",
            &["v"],
            "exceptionResume",
            "noActiveHandler",
        ),
    );
    // resume: anObject   self isResumable ifFalse: [^ self error: 'not resumable']. ^ self primResume: anObject
    w.install(
        c,
        false,
        &method(
            c,
            "resume:",
            &["v"],
            &[],
            vec![
                sym("isResumable"),
                strlit("not resumable"),
                sym("error:"),
                sym("primResume:"),
            ],
            &[
                ps(),
                send(0, 0),
                jt("ok"),
                ps(),
                pl(1),
                send(2, 1),
                ret(),
                label("ok"),
                ps(),
                pt(0),
                send(3, 1),
                ret(),
            ],
        ),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "resume",
            &[],
            &[],
            vec![sym("resume:")],
            &[ps(), pnil(), send(0, 1), ret()],
        ),
    );
    // pass ^ self isResumable ifTrue: [self resume: self outer] ifFalse: [self outer]
    w.install(
        c,
        false,
        &method(
            c,
            "pass",
            &[],
            &[],
            vec![sym("isResumable"), sym("outer"), sym("resume:")],
            &[
                ps(),
                send(0, 0),
                jf("no"),
                ps(),
                ps(),
                send(1, 0),
                send(2, 1),
                ret(),
                label("no"),
                ps(),
                send(1, 0),
                ret(),
            ],
        ),
    );
    // outer <exceptionOuter> ^ self defaultAction
    w.install(
        c,
        false,
        &prim_method(
            c,
            "outer",
            &[],
            &[],
            vec![sym("defaultAction")],
            &[ps(), send(0, 0), ret()],
            "exceptionOuter",
        ),
    );
    w.install(
        c,
        false,
        &method(c, "defaultAction", &[], &[], vec![], &[pnil(), ret()]),
    );
    w.install(
        c,
        false,
        &method(c, "isResumable", &[], &[], vec![], &[ptrue(), ret()]),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "description",
            &[],
            &[],
            vec![sym("class"), sym("name")],
            &[ps(), send(0, 0), send(1, 0), ret()],
        ),
    );
    // Error >> defaultAction <unhandledException> ^ self primitiveFailed ; isResumable ^ false
    w.install(
        "Error",
        false,
        &fails(
            "Error",
            "defaultAction",
            &[],
            "unhandledException",
            "unhandledFailed",
        ),
    );
    w.install(
        "Error",
        false,
        &method("Error", "isResumable", &[], &[], vec![], &[pfalse(), ret()]),
    );
    w.install(
        "MessageNotUnderstood",
        false,
        &ivar("MessageNotUnderstood", "message", 2),
    );
    w.install(
        "MessageNotUnderstood",
        false,
        &ivar_set("MessageNotUnderstood", "message:", 2),
    );
    w.install(
        "MessageNotUnderstood",
        false,
        &ivar("MessageNotUnderstood", "receiver", 3),
    );
    w.install(
        "MessageNotUnderstood",
        false,
        &ivar_set("MessageNotUnderstood", "receiver:", 3),
    );
    w.install(
        "MessageNotUnderstood",
        false,
        &method(
            "MessageNotUnderstood",
            "isResumable",
            &[],
            &[],
            vec![],
            &[ptrue(), ret()],
        ),
    );
    w.install("Message", false, &ivar("Message", "selector", 0));
    w.install("Message", false, &ivar("Message", "arguments", 1));
    w.install("ZeroDivide", false, &ivar("ZeroDivide", "dividend", 2));
}

fn processes(w: &mut World) {
    w.install(
        "ProcessorScheduler",
        false,
        &fails(
            "ProcessorScheduler",
            "activeProcess",
            &[],
            "activeProcess",
            "noProcess",
        ),
    );
    w.install(
        "ProcessorScheduler",
        false,
        &fails(
            "ProcessorScheduler",
            "yield",
            &[],
            "processYield",
            "yieldFailed",
        ),
    );
    w.install(
        "Process",
        false,
        &fails("Process", "name", &[], "processName", "nameFailed"),
    );
    w.install(
        "Process",
        false,
        &fails("Process", "name:", &["s"], "processSetName", "notSelf"),
    );
    w.install(
        "Process",
        false,
        &fails(
            "Process",
            "isTerminated",
            &[],
            "processIsTerminated",
            "noAuthority",
        ),
    );
    w.global_instance("Processor", "ProcessorScheduler");
    let c = "DynamicBinding";
    w.install(
        c,
        true,
        &method(
            "DynamicBinding class",
            "default:",
            &["d"],
            &[],
            vec![sym("basicNew"), sym("setDefault:")],
            &[ps(), send(0, 0), pt(0), send(1, 1), ret()],
        ),
    );
    w.install(c, false, &ivar_set(c, "setDefault:", 0));
    w.install(
        c,
        false,
        &fails(c, "isBound", &[], "dynamicBindingIsBound", "isBoundFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "privateValue", &[], "dynamicBindingValue", "unbound"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "privateBind:",
            &["v"],
            "dynamicBindingBind",
            "bindFailed",
        ),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "privateUnbind",
            &[],
            "dynamicBindingUnbind",
            "unbindFailed",
        ),
    );
    // value ^ self isBound ifTrue: [self privateValue] ifFalse: [default]
    w.install(
        c,
        false,
        &method(
            c,
            "value",
            &[],
            &[],
            vec![sym("isBound"), sym("privateValue")],
            &[
                ps(),
                send(0, 0),
                jf("dflt"),
                ps(),
                send(1, 0),
                ret(),
                label("dflt"),
                prv(0),
                ret(),
            ],
        ),
    );
    // value: anObject during: aBlock
    //   | wasBound previous | wasBound := self isBound. previous := wasBound ifTrue: [self privateValue] ifFalse: [nil].
    //   self privateBind: anObject. ^ aBlock ensure: [wasBound ifTrue: [self privateBind: previous] ifFalse: [self privateUnbind]]
    let cleanup = block(
        &[],
        &[],
        vec![sym("privateBind:"), sym("privateUnbind")],
        &[
            pot(1, 2),
            jf("unbind"),
            ps(),
            pot(1, 3),
            send(0, 1),
            retb(),
            label("unbind"),
            ps(),
            send(1, 0),
            retb(),
        ],
    );
    w.install(
        c,
        false,
        &method(
            c,
            "value:during:",
            &["v", "aBlock"],
            &["wasBound", "previous"],
            vec![
                sym("isBound"),
                sym("privateValue"),
                sym("privateBind:"),
                cleanup,
                sym("ensure:"),
            ],
            &[
                ps(),
                send(0, 0),
                pst(2),
                pt(2),
                jf("unbound"),
                ps(),
                send(1, 0),
                jmp("store"),
                label("unbound"),
                pnil(),
                label("store"),
                pst(3),
                ps(),
                pt(0),
                send(2, 1),
                pop(),
                pt(1),
                blk(3),
                send(4, 1),
                ret(),
            ],
        ),
    );
}

fn contexts(w: &mut World) {
    let c = "Context";
    w.install(
        c,
        false,
        &fails(c, "sender", &[], "contextSender", "senderFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "method", &[], "contextMethod", "methodFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "receiver", &[], "contextReceiver", "receiverFailed"),
    );
    w.install(c, false, &fails(c, "pc", &[], "contextPC", "pcFailed"));
    w.install(
        c,
        false,
        &fails(c, "home", &[], "contextHome", "homeFailed"),
    );
    w.install(
        c,
        false,
        &fails(c, "tempAt:", &["i"], "contextTempAt", "outOfBounds"),
    );
    w.install(
        c,
        false,
        &fails(
            c,
            "tempAt:put:",
            &["i", "v"],
            "contextTempAtPut",
            "outOfBounds",
        ),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "selector",
            &[],
            &[],
            vec![sym("method"), sym("selector")],
            &[ps(), send(0, 0), send(1, 0), ret()],
        ),
    );
}

fn ownership(w: &mut World) {
    w.install(
        "OwnedRegion",
        true,
        &fails(
            "OwnedRegion class",
            "create",
            &[],
            "regionCreate",
            "noRegion",
        ),
    );
    w.install("OwnedRegion", false, &ivar("OwnedRegion", "descriptor", 0));
    w.install("OwnedRegion", false, &ivar("OwnedRegion", "control", 1));
    // allocateDuring: aBlock ^ AllocationDomain select: control during: aBlock
    w.install(
        "OwnedRegion",
        false,
        &method(
            "OwnedRegion",
            "allocateDuring:",
            &["aBlock"],
            &[],
            vec![glob("AllocationDomain"), sym("select:during:")],
            &[pg(0), prv(1), pt(0), send(1, 2), ret()],
        ),
    );
    w.install(
        "OwnedRegion",
        false,
        &method(
            "OwnedRegion",
            "isSealed",
            &[],
            &[],
            vec![sym("isSealed")],
            &[prv(0), send(0, 0), ret()],
        ),
    );
    w.install(
        "RegionControl",
        false,
        &fails(
            "RegionControl",
            "descriptor",
            &[],
            "regionControlDescriptor",
            "descriptorFailed",
        ),
    );
    w.install(
        "RegionDescriptor",
        false,
        &ivar("RegionDescriptor", "regionId", 0),
    );
    w.install(
        "RegionDescriptor",
        false,
        &fails(
            "RegionDescriptor",
            "isSealed",
            &[],
            "regionIsSealed",
            "isSealedFailed",
        ),
    );
    let c = "AllocationDomain";
    w.install(
        c,
        true,
        &fails(
            "AllocationDomain class",
            "current",
            &[],
            "allocationDomainCurrent",
            "currentFailed",
        ),
    );
    w.install(
        c,
        true,
        &fails(
            "AllocationDomain class",
            "privateSelect:",
            &["a"],
            "allocationDomainSelect",
            "selectFailed",
        ),
    );
    // select: anAuthority during: aBlock | previous | previous := self current. self privateSelect: anAuthority. ^ aBlock ensure: [self privateSelect: previous]
    let cleanup = block(
        &[],
        &[],
        vec![sym("privateSelect:")],
        &[ps(), pot(1, 2), send(0, 1), retb()],
    );
    w.install(
        c,
        true,
        &method(
            "AllocationDomain class",
            "select:during:",
            &["a", "aBlock"],
            &["previous"],
            vec![
                sym("current"),
                sym("privateSelect:"),
                cleanup,
                sym("ensure:"),
            ],
            &[
                ps(),
                send(0, 0),
                pst(2),
                ps(),
                pt(0),
                send(1, 1),
                pop(),
                pt(1),
                blk(2),
                send(3, 1),
                ret(),
            ],
        ),
    );
}

fn system(w: &mut World) {
    w.install(
        "TranscriptStream",
        false,
        &fails(
            "TranscriptStream",
            "primWrite:",
            &["s"],
            "transcriptWrite",
            "writeFailed",
        ),
    );
    w.install(
        "TranscriptStream",
        false,
        &method(
            "TranscriptStream",
            "show:",
            &["s"],
            &[],
            vec![sym("primWrite:")],
            &[ps(), pt(0), send(0, 1), ret()],
        ),
    );
    w.global_instance("Transcript", "TranscriptStream");
}

fn dictionary(w: &mut World) {
    let c = "IdentityDictionary";
    w.install(
        c,
        true,
        &method(
            "IdentityDictionary class",
            "new:",
            &["count"],
            &[],
            vec![sym("basicNew"), sym("init:")],
            &[ps(), send(0, 0), pt(0), send(1, 1), ret()],
        ),
    );
    // init: count  keys := Array basicNew: count. values := Array basicNew: count. size := 0
    w.install(
        c,
        false,
        &method(
            c,
            "init:",
            &["count"],
            &[],
            vec![glob("Array"), sym("basicNew:"), int(0)],
            &[
                pg(0),
                pt(0),
                send(1, 1),
                psrv(0),
                pg(0),
                pt(0),
                send(1, 1),
                psrv(1),
                pl(2),
                psrv(2),
                ps(),
                ret(),
            ],
        ),
    );
    // at: key put: value  size := size + 1. keys basicAt: size put: key. values basicAt: size put: value. ^ value
    w.install(
        c,
        false,
        &method(
            c,
            "at:put:",
            &["k", "v"],
            &[],
            vec![int(1), sym("basicAt:put:")],
            &[
                prv(2),
                pl(0),
                sp(S::Plus),
                psrv(2),
                prv(0),
                prv(2),
                pt(0),
                send(1, 2),
                pop(),
                prv(1),
                prv(2),
                pt(1),
                send(1, 2),
                pop(),
                pt(1),
                ret(),
            ],
        ),
    );
    w.install(c, false, &ivar(c, "size", 2));
    w.install(
        c,
        false,
        &method(
            c,
            "keyAt:",
            &["i"],
            &[],
            vec![sym("basicAt:")],
            &[prv(0), pt(0), send(0, 1), ret()],
        ),
    );
    w.install(
        c,
        false,
        &method(
            c,
            "valueAt:",
            &["i"],
            &[],
            vec![sym("basicAt:")],
            &[prv(1), pt(0), send(0, 1), ret()],
        ),
    );
}

fn values(w: &mut World) {
    // Pt class >> x: ax y: ay | p | p := self basicNew. p setX: ax y: ay. ^ p complete
    w.install(
        "Pt",
        true,
        &method(
            "Pt class",
            "x:y:",
            &["ax", "ay"],
            &["p"],
            vec![sym("basicNew"), sym("setX:y:"), sym("complete")],
            &[
                ps(),
                send(0, 0),
                pst(2),
                pt(2),
                pt(0),
                pt(1),
                send(1, 2),
                pop(),
                pt(2),
                send(2, 0),
                ret(),
            ],
        ),
    );
    w.install(
        "Pt",
        false,
        &method(
            "Pt",
            "setX:y:",
            &["ax", "ay"],
            &[],
            vec![],
            &[pt(0), psrv(0), pt(1), psrv(1), ps(), ret()],
        ),
    );
    w.install("Pt", false, &ivar("Pt", "x", 0));
    w.install("Pt", false, &ivar("Pt", "y", 1));
    w.install("TestObject", false, &ivar("TestObject", "x", 0));
    w.install("TestObject", false, &ivar_set("TestObject", "x:", 0));
    w.install("TestObject", false, &ivar("TestObject", "y", 1));
    w.install("TestObject", false, &ivar_set("TestObject", "y:", 1));
    w.install(
        "TestObject",
        false,
        &method(
            "TestObject",
            "setX:y:",
            &["ax", "ay"],
            &[],
            vec![],
            &[pt(0), psrv(0), pt(1), psrv(1), ps(), ret()],
        ),
    );
    w.install(
        "TestObject",
        false,
        &constant("TestObject", "describe", sym("base")),
    );
    w.install(
        "TestObject",
        false,
        &method(
            "TestObject",
            "double:",
            &["n"],
            &[],
            vec![int(2)],
            &[pt(0), pl(0), sp(S::Times), ret()],
        ),
    );
    w.install(
        "TestSub",
        false,
        &method(
            "TestSub",
            "describe",
            &[],
            &[],
            vec![sym("describe")],
            &[ps(), ssend(0, 0), ret()],
        ),
    );
    w.install(
        "TestSub",
        false,
        &method(
            "TestSub",
            "doubleDescribe",
            &[],
            &[],
            vec![sym("describe")],
            &[ps(), send(0, 0), ret()],
        ),
    );
    // Array >> do: aBlock | i | i := 1. [i <= self basicSize] whileTrue: [aBlock value: (self basicAt: i). i := i + 1]
    w.install(
        "Array",
        false,
        &method(
            "Array",
            "do:",
            &["aBlock"],
            &["i"],
            vec![int(1), sym("basicSize"), sym("basicAt:"), sym("value:")],
            &[
                pl(0),
                pst(1),
                label("loop"),
                pt(1),
                ps(),
                send(1, 0),
                sp(S::LessOrEqual),
                jf("end"),
                pt(0),
                ps(),
                pt(1),
                send(2, 1),
                send(3, 1),
                pop(),
                pt(1),
                pl(0),
                sp(S::Plus),
                pst(1),
                jb("loop"),
                label("end"),
                ps(),
                ret(),
            ],
        ),
    );
}

fn scripts(w: &mut World) {
    // Script >> log: anObject   log isNil ifTrue: [log := Array basicNew: 64. count := 0]. count := count + 1. log basicAt: count put: anObject. ^ anObject
    w.install(
        "Script",
        false,
        &method(
            "Script",
            "log:",
            &["o"],
            &[],
            vec![
                glob("Array"),
                int(64),
                sym("basicNew:"),
                int(0),
                int(1),
                sym("basicAt:put:"),
            ],
            &[
                prv(0),
                pnil(),
                sp(S::Identical),
                jf("have"),
                pg(0),
                pl(1),
                send(2, 1),
                psrv(0),
                pl(3),
                psrv(1),
                label("have"),
                prv(1),
                pl(4),
                sp(S::Plus),
                psrv(1),
                prv(0),
                prv(1),
                pt(0),
                send(5, 2),
                pop(),
                pt(0),
                ret(),
            ],
        ),
    );
}
