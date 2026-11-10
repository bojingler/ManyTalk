//! The Level 0 levers' census (ADR-029 A.2; slice WS-P7.1) end to end, under the measuring build:
//! `cargo test -p manytalk --features level0-bound --test level0_bound`. It tests what A.2 says the
//! slice must — the fresh test, the one thing that could under-admit: an object allocated inside
//! the extent and read there, also through a callee's accessor, never sets `o` on that
//! activation, and a `collect:`'s result Array written through `at:put:` is older for the `at:put:`
//! and fresh for the `collect:` — and the over-admission claims it can: a collection during the
//! extent, a `Dup`, a `Jump` followed. The other pieces of the record (the levers' table, the
//! maximal admitted activations, the older test's suffix) have the module's unit tests.

#![cfg(feature = "level0-bound")]

use std::path::{Path, PathBuf};
use std::process::Command;

const W: u64 = 1;
const O: u64 = 2;
const G: u64 = 16;

const STORE: u64 = 1 << 0;
const TEMP: u64 = 1 << 1;
const PUSH: u64 = 1 << 2;

/// A kernel image built by this binary, in a per-test directory.
fn image(name: &str) -> PathBuf {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let dir = std::env::temp_dir().join(format!(
        "manytalk-level0-bound-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    let built = Command::new(env!("CARGO_BIN_EXE_manytalk"))
        .args([
            "build",
            corpus.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .output()
        .expect("manytalk runs");
    assert!(built.status.success(), "{built:?}");
    image
}

/// The statement defining the test class `L0BFresh` with its methods, each compiled in the image.
fn prelude() -> String {
    let methods: [(&str, &str); 8] = [
        ("x", "x ^ x"),
        ("x:", "x: v x := v"),
        ("fresh", "fresh | o | o := self class new. o x: 5. ^ o x"),
        (
            "collectFresh",
            "collectFresh ^ #(1 2 3) collect: [ :i | i + 1 ]",
        ),
        (
            "readAfterGc:",
            "readAfterGc: old RuntimeDiagnostics collectGarbage. ^ old x",
        ),
        ("readNoGc:", "readNoGc: old ^ old x"),
        (
            "jumped:",
            "jumped: c ^ (c ifTrue: [ self one: 1 ] ifFalse: [ self two: 2 ]) + 1",
        ),
        ("cascaded", "cascaded ^ self class new x: 1; x: 2; x"),
    ];
    let mut out = String::from(
        "| d b inst old | d := Behavior primDefine: { #name -> #L0BFresh. #superclass -> \
         #IdentityObject. #instVars -> #('x'). #classInstVars -> #(). #category -> \
         #'Level0-Bound' }. d privateSealDefined. b := d primBind. ",
    );
    for (selector, source) in methods
        .iter()
        .chain([("one:", "one: n ^ n"), ("two:", "two: n ^ n")].iter())
    {
        out.push_str(&format!(
            "b addSelector: #{selector} withMethod: (Compiler compile: '{}' in: b classified: \
             #b). ",
            source.replace('\'', "''")
        ));
    }
    out.push_str("inst := b new. old := b new. old x: 7. ");
    out
}

/// One line of JSON's row for `name`: its `(eor, eand, nmask)`.
fn method_row(json: &str, name: &str) -> Option<(u64, u64, u64)> {
    let key = format!("\"{name}\":{{");
    let at = json.find(&key)? + key.len();
    let rest = &json[at..];
    let end = rest.find('}')?;
    let row = &rest[..end];
    let number = |field: &str| -> u64 {
        let f = format!("\"{field}\":");
        let i = row.find(&f).expect("field") + f.len();
        let digits: String = row[i..].chars().take_while(char::is_ascii_digit).collect();
        digits.parse().expect("digits")
    };
    Some((number("eor"), number("eand"), number("nmask")))
}

/// Runs `doit` under the census and answers the report.
fn census(image: &Path, doit: &str) -> String {
    let file = image.with_extension("bound.json");
    let _ = std::fs::remove_file(&file);
    let run = Command::new(env!("CARGO_BIN_EXE_manytalk"))
        .env("MANYTALK_LEVEL0_BOUND", &file)
        .args([
            "run",
            "--image",
            image.to_str().unwrap(),
            "--reference",
            "--eval",
        ])
        .arg(doit)
        .output()
        .expect("manytalk runs");
    assert!(
        run.status.success(),
        "stdout {} stderr {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    std::fs::read_to_string(&file).expect("the census's report")
}

#[test]
fn an_object_allocated_inside_the_extent_never_sets_o_on_that_activation() {
    let image = image("fresh");
    let doit = format!("{} inst fresh. inst collectFresh. 0", prelude());
    let json = census(&image, &doit);
    // The object allocated in `fresh` and read through its accessor: `o` on the accessor (the
    // object is older than the accessor's entry), never on `fresh` (A.2's fresh test).
    let (fresh, _, _) = method_row(&json, "L0BFresh>>fresh").expect("the fresh row");
    assert_eq!(fresh & (O | W), 0, "fresh: {fresh}");
    let (accessor, _, _) = method_row(&json, "L0BFresh>>x").expect("the accessor's row");
    assert_eq!(accessor & O, O, "x: {accessor}");
    let (writer, _, _) = method_row(&json, "L0BFresh>>x:").expect("the setter's row");
    assert_eq!(writer & W, W, "x:: {writer}");
    // `collect:`'s result is fresh for the `collect:` and older for its `at:put:`.
    let (collect, _, _) =
        method_row(&json, "SequenceableCollection>>collect:").expect("the collect: row");
    assert_eq!(collect & W, 0, "collect: {collect}");
    let (at_put, _, _) = method_row(&json, "Array>>at:put:").expect("the at:put: row");
    assert_eq!(at_put & W, W, "at:put: {at_put}");
    // The collect's block: by `value:`, its result the last operand of an `at:put:` send.
    let (_, _, block_n) = method_row(&json, "L0BFresh>>collectFresh[]").expect("the block's row");
    assert_eq!(block_n, STORE, "the block's N: {block_n}");
}

#[test]
fn a_collection_during_the_extent_over_admits() {
    let image = image("gc");
    // `readAfterGc:` collects and then reads an object older than its entry: after the
    // collection everything older reads fresh, so it stays without `o` (its `g` is the
    // collection primitive's); `readNoGc:` reads the same object and gets `o`.
    let doit = format!("{} inst readAfterGc: old. inst readNoGc: old. 0", prelude());
    let json = census(&image, &doit);
    let (after, _, _) = method_row(&json, "L0BFresh>>readAfterGc:").expect("row");
    assert_eq!(after & O, 0, "readAfterGc: {after}");
    assert_eq!(after & G, G, "the collection primitive: {after}");
    let (plain, _, _) = method_row(&json, "L0BFresh>>readNoGc:").expect("row");
    assert_eq!(plain & O, O, "readNoGc: {plain}");
}

#[test]
fn a_jump_is_followed_and_a_dup_counts_as_temp() {
    let image = image("n");
    // `jumped:`: `self one: 1`'s next bytecode is a `Jump` over the false arm, followed to the
    // `push 1` of the `+` (a naive decoder stopping at the `Jump` would say `temp`, the rule for
    // an unlisted bytecode). `cascaded`: the receiver `self class new` is `Dup`-ed for the
    // cascade: `temp`.
    let doit = format!("{} inst jumped: true. inst cascaded. 0", prelude());
    let json = census(&image, &doit);
    let (_, _, one) = method_row(&json, "L0BFresh>>one:").expect("row");
    assert_eq!(one, PUSH, "one:'s N: {one}");
    let (_, _, new) = method_row(&json, "Behavior>>new").expect("the new row");
    assert_eq!(new & TEMP, TEMP, "new's N, a Dup: {new}");
}

#[test]
fn a_no_record_candidacy_is_counted_under_the_flag() {
    // K row 6's count: the flagged run reports the candidacies (none of a method left without
    // a record here: the report's shape is what this checks).
    let image = image("flag");
    let file = image.with_extension("bound.json");
    let run = Command::new(env!("CARGO_BIN_EXE_manytalk"))
        .env("MANYTALK_LEVEL0_BOUND", &file)
        .args([
            "run",
            "--image",
            image.to_str().unwrap(),
            "--reference",
            "--level0=broad",
            "--eval",
            "3 + 4",
        ])
        .output()
        .expect("manytalk runs");
    assert!(run.status.success());
    let report = std::fs::read_to_string(&file).expect("the report");
    assert!(report.contains("\"mode\":\"no-record\""), "{report}");
    assert!(report.contains("\"no_record_sends\":"), "{report}");
    assert!(report.contains("\"candidates\":"), "{report}");
}
