//! The process-local young space's audit of the primitives (ADR-037 B.2; slice WS-Y1; the
//! administrator's decisions D193 and D195): the registry's column `escape`
//! (`mt_interp::primitives::EscapeClass`, ADR-030 D.2), its statement in `corpus/PRIMITIVES.md`
//! ("The young space's audit"), and a test per class, as far as it can be mechanical.
//!
//! - **The contract**: the document's *safe*, *escapeArgs* and *handover* (slice WS-Y3b) rows are
//!   exactly the registry's, over the kernel's, the facilities' and the transactions' tables,
//!   every other row *freeze*; ADR-030 D.1's sites among the primitives (`basicNew`, `basicNew:`)
//!   are safe; and no safe row of a category that writes the runtime's tables on the program's
//!   behalf — authority, reflective modification, independent creation — and no handover row that
//!   writes code is audited out of *freeze*.
//! - ***safe***: a row's calls keep nothing past the call. A doit under the reference executor runs
//!   each safe row's probe — its selector sent with fresh receivers and arguments, built from the
//!   iteration's index, reaching the row's function — a hundred times, twice, and reads the live
//!   words a requested collection leaves before, between and after ([`SAFE_PROBES`]): a function
//!   that kept a receiver, an argument or a result in Rust memory, in its own tables or in another
//!   domain would leave them live, and the probe reads every one of them as growth. Every safe row
//!   needs its probe, so a row the audit adds is probed when it is added. A control that keeps its
//!   objects shows the reading sees them.
//! - ***escapeArgs***: a row hands its argument itself to another domain, which keeps it: the value
//!   `sharedAtPut` stores is the very object a child process reads from the cell, the argument
//!   `actorSend` carries is the very object the actor's turn stores, and both stay live after the
//!   sender drops them. A copy would need no escape; these do.
//! - ***handover***: a row that hands other processes its closures, a creation the creator's
//!   bindings too (ADR-037 B.2 as amended by slice WS-Y3b): writes no code; its creations, an
//!   actor's close, a storage and a region run under the space's checks with local objects handed
//!   over ([`the_safe_rows_probes_keep_the_local_space_s_invariants`]).
//! - ***freeze***: the default of every row (`PrimitiveEntry::new`; the registry's unit test
//!   `a_row_the_audit_has_not_reached_freezes_its_domain`), and every row the contract does not
//!   list.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use mt_bytecode::EffectCategory as E;
use mt_interp::primitives::{EscapeClass, PrimitiveEntry};

/// Every row of the registry `manytalk` assembles (ADR-011 C.4; ADR-019 A.7).
fn rows() -> Vec<&'static PrimitiveEntry> {
    [
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The names of the rows of class `class`.
fn of_class(class: EscapeClass) -> BTreeSet<String> {
    rows()
        .into_iter()
        .filter(|row| row.escape == class)
        .map(|row| row.name.to_owned())
        .collect()
}

/// The rows `corpus/PRIMITIVES.md`'s section "The young space's audit" lists under `class`: every
/// name in backquotes in the second cell of a table row whose first cell is the class's symbol.
fn documented(class: EscapeClass) -> BTreeSet<String> {
    let contract = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/PRIMITIVES.md"),
    )
    .expect("the contract");
    let start = contract
        .find("## The young space's audit")
        .expect("the section of the young space's audit");
    let section = &contract[start..];
    let section = &section[..section[3..]
        .find("\n## ")
        .map_or(section.len(), |end| end + 3)];
    let prefix = format!("| {} | ", class.symbol());
    let mut names = BTreeSet::new();
    for line in section.lines().filter(|line| line.starts_with(&prefix)) {
        let cell = line[prefix.len()..].split(" | ").next().unwrap_or_default();
        for name in cell.split('`').skip(1).step_by(2) {
            assert!(names.insert(name.to_owned()), "{name} is listed twice");
        }
    }
    names
}

#[test]
fn the_contract_states_every_rows_escape_class() {
    let safe = of_class(EscapeClass::Safe);
    let escape_args = of_class(EscapeClass::EscapeArgs);
    assert_eq!(documented(EscapeClass::Safe), safe, "the safe rows");
    assert_eq!(
        documented(EscapeClass::EscapeArgs),
        escape_args,
        "the escapeArgs rows"
    );
    assert!(
        documented(EscapeClass::Freeze).is_empty(),
        "freeze is every row not listed: the table lists none"
    );
    let handover = of_class(EscapeClass::Handover);
    assert_eq!(
        documented(EscapeClass::Handover),
        handover,
        "the handover rows"
    );
    // Slice WS-Y1's audit: 77 safe rows and 2 escapeArgs rows; slice WS-Y3's
    // `collectLocalGarbage`; slice WS-Y3b's 47 safe rows and 6 handover rows (`childCreate`,
    // `actorSpawn`, `scopeFork`, `actorClose`, `sharedStorageCreate`, `regionCreate`), and two more, the
    // creations `actorCreateWith` and `actorCreateFrom`; slice
    // WS-RG's safe `allocationDomainAdmits`; without `identityEqual` and `identityHash`, which the
    // runtime answers itself (§1.7.4); the safe `exceptionIsResumable` (§18.3) and `numberAsFloat`;
    // fourteen safe rows of TESSERA's (ADR-T01, table F and B.4); the two accesses to a variable
    // by its name and the two to all of them in one step (§28.1, §28.3; slice WS-LY5); the three
    // of letters and case (§1.11); `actorSenderBinding` (ADR-017); and the collections' two accesses
    // to an element (slice WS-SP1), 150 in all.
    // A change of the audit changes the counts here, in ADR-037 B.2 and in the table together.
    assert_eq!((safe.len(), escape_args.len(), handover.len()), (150, 2, 8));
    let names: BTreeSet<&str> = rows().into_iter().map(|row| row.name).collect();
    for name in safe.iter().chain(&escape_args).chain(&handover) {
        assert!(names.contains(name.as_str()), "{name} is a row");
    }
    // ADR-030 D.1's sites among the primitives.
    for name in ["basicNew", "basicNewSize"] {
        assert!(safe.contains(name), "{name}: ADR-030 D.1's site is safe");
    }
    for row in rows() {
        // A placeholder fails into its body and was read by nobody: it stays freeze.
        if !row.implemented {
            assert_eq!(row.escape, EscapeClass::Freeze, "{}", row.name);
        }
        match row.escape {
            EscapeClass::Safe => assert!(
                !matches!(
                    row.effect,
                    E::Authority | E::ReflectiveModification | E::IndependentCreation
                ),
                "{}: a safe row writes no authority, code or new execution ({:?})",
                row.name,
                row.effect
            ),
            EscapeClass::EscapeArgs => assert!(
                !matches!(row.effect, E::Authority | E::ReflectiveModification),
                "{}: an escapeArgs row writes no authority or code ({:?})",
                row.name,
                row.effect
            ),
            EscapeClass::Handover => assert!(
                !matches!(row.effect, E::ReflectiveModification),
                "{}: a handover writes no code ({:?})",
                row.name,
                row.effect
            ),
            EscapeClass::Freeze => {}
        }
    }
}

/// Each safe row's probe: Smalltalk whose evaluation, with `i` the iteration's index, sends the
/// row's selector (through its corpus method) to fresh receivers and arguments and drops whatever
/// it answers, the row's function reached on every call (the review's item 10, checked once with
/// the measuring build `interp-stats`' counts by primitive). `clockSleepMillis` sleeps a
/// millisecond, so that it parks; `stdioReadLine` runs to the host's refusal here, which grants
/// the line channel to `manytalk mcp`'s serving process alone, and reaches the host's read in
/// [`stdio_read_line_reaches_the_hosts_read_through_the_line_channel`]. The doit's prelude
/// ([`prelude`]) binds `log`, `control` (the actor's control), `actor`, `fut`, `task`,
/// `binding`, `long`, `bytes`, `block` and `ref`.
const SAFE_PROBES: &[(&str, &str)] = &[
    ("semanticEqual", "IdentityObject new = IdentityObject new"),
    ("semanticHash", "IdentityObject new hash"),
    ("objectClass", "(Array new: i \\\\ 4) class"),
    ("objectClassOf", "Behavior classOf: (Array new: 1)"),
    ("objectIsShared", "(Array new: 1) basicIsShared"),
    (
        "performWithArguments",
        "(Array new: 2) perform: #at:put: withArguments: { 1. Array new: 1 }",
    ),
    ("instVarAt", "(OrderedCollection new) instVarAt: 1"),
    (
        "instVarAtPut",
        "(OrderedCollection new) instVarAt: 1 put: (Array new: 2)",
    ),
    (
        "instVarNamed",
        "(OrderedCollection new) instVarNamed: #array",
    ),
    (
        "instVarNamedPut",
        "(OrderedCollection new) instVarNamed: #array put: (Array new: 2)",
    ),
    (
        "namedSlots",
        "(OrderedCollection new) basicNamedSlotsAfter: nil names: true",
    ),
    (
        "namedSlotsReplace",
        "(OrderedCollection new) basicReplaceNamedSlots: { 1. 0 } by: { Array new: 2. 3 } from: 1 to: 2 after: nil",
    ),
    ("basicAt", "(Array with: (Array new: 1)) basicAt: 1"),
    (
        "basicAtPut",
        "(Array new: 2) basicAt: 1 put: (Array new: 3)",
    ),
    ("elementAt", "(Array with: (Array new: 1)) at: 1"),
    ("elementAtPut", "(Array new: 2) at: 1 put: (Array new: 3)"),
    ("basicSize", "(Array new: i \\\\ 5) basicSize"),
    (
        "shallowCopy",
        "(Array with: (Array new: 1) with: i) shallowCopy",
    ),
    ("basicNew", "OrderedCollection basicNew"),
    ("basicNewSize", "Array basicNew: i \\\\ 7"),
    ("valueComplete", "i -> (Array new: 1) hash"),
    ("valueDescriptor", "Association valueDescriptor"),
    ("behaviorSuperclass", "Array superclass"),
    ("behaviorName", "Array class name"),
    ("behaviorNameOf", "Behavior nameOf: Array class"),
    ("behaviorPackageOf", "Behavior primPackageOf: Array"),
    (
        "behaviorInstVarNames",
        "OrderedCollection instanceVariableNames",
    ),
    ("behaviorInstanceShape", "Array instanceShape"),
    ("behaviorSubclasses", "Collection subclasses"),
    ("behaviorMethodDictionary", "Association methodDictionary"),
    ("behaviorMethodAt", "Array primMethodAt: #size"),
    (
        "behaviorReadOf",
        "Behavior instanceVariableNamesOf: OrderedCollection",
    ),
    ("classVariableNames", "Array classVariableNames"),
    ("classSideDeclarations", "Array classSideDeclarations"),
    ("globalBinding", "Smalltalk bindingAt: #Array"),
    ("methodLiterals", "(Object >> #printString) literals"),
    ("methodSelector", "(Object >> #printString) selector"),
    ("methodClass", "(Object >> #printString) methodClass"),
    ("methodCategory", "(Object >> #printString) category"),
    ("methodSource", "(Object >> #printString) sourceCode"),
    ("methodPragmas", "(Object >> #printString) pragmas"),
    ("blockValue", "block value: (Array new: 1)"),
    (
        "blockValueWithArguments",
        "block valueWithArguments: (Array with: (Array new: 1))",
    ),
    ("blockNumArgs", "block numArgs"),
    (
        "characterCodePoint",
        "(Character value: 65 + (i \\\\ 26)) codePoint",
    ),
    (
        "characterFromCodePoint",
        "Character value: 97 + (i \\\\ 26)",
    ),
    (
        "characterProperty",
        "(Character value: 220 + (i \\\\ 26)) isLetter",
    ),
    (
        "characterCase",
        "(Character value: 224 + (i \\\\ 26)) asUppercase",
    ),
    ("stringCase", "('stra\u{df}e' , i printString) asUppercase"),
    ("stringAt", "(long , i printString) at: 40"),
    ("stringSize", "(long , i printString) size"),
    (
        "stringAsSymbol",
        "('youngSpaceProbe' , i printString) asSymbol",
    ),
    ("symbolAsString", "#youngSpaceProbe asString"),
    ("stringEncodeUtf8", "(long , i printString) asByteArray"),
    (
        "bytesDecodeUtf8",
        "bytes decodeUtf8From: 1 to: 10 + (i \\\\ 10)",
    ),
    (
        "byteBufferAsByteArray",
        "(ByteBuffer new: 8) byteArrayFrom: 1 to: 4",
    ),
    (
        "stringBuilderNextPut",
        "| b | b := StringBuilder new. 1 to: 40 do: [ :k | b nextPut: $a ]. b",
    ),
    (
        "stringBuilderNextPutAll",
        "| b | b := StringBuilder new. b nextPutAll: long; nextPutAll: long. b",
    ),
    ("integerArithmetic", "(SmallInteger maxVal + i) * 3"),
    (
        "integerCompare",
        "(SmallInteger maxVal + i) < (SmallInteger maxVal + 7)",
    ),
    ("integerAsFloat", "(SmallInteger maxVal + i) asFloat"),
    ("numberAsFloat", "(i/7) asFloat"),
    ("smallIntegerMaxVal", "SmallInteger maxVal"),
    ("floatArithmetic", "(1.0e300 + i) * 2.5"),
    ("floatCompare", "(1.0e300 + i) < 2.5"),
    ("numberCompare", "(1/3) < (i/7)"),
    ("floatFunction", "(2.0e300 + i) sqrt"),
    ("floatTruncated", "(2.5e20 * i) truncated"),
    ("floatPrintString", "(1.0e300 + i) shortestPrintString"),
    ("globalAt", "Smalltalk primAt: #Array"),
    (
        "codeModificationState",
        "RuntimeDiagnostics codeModificationEpoch",
    ),
    ("clockSleepMillis", "SystemClock sleepMillis: 1"),
    ("clockMonotonicMillis", "SystemClock monotonicMillis"),
    (
        "stdioReadLine",
        "[ SystemStdio primReadLine ] on: Error do: [ :e | nil ]",
    ),
    ("checkpointReach", "Checkpoint reach: #youngSpaceProbe"),
    ("processYield", "Processor yield"),
    ("dynamicBindingIsBound", "binding isBound"),
    (
        "dynamicBindingValue",
        "binding value: (Array new: 1) during: [ binding value ]",
    ),
    ("sharedAt", "ref at: 1"),
    ("futureState", "fut state"),
    ("taskObservation", "task observation"),
    ("actorCurrent", "Actor current"),
    (
        "actorMessageSelector",
        "(actor request: #currentActor) observation value",
    ),
    (
        "actorMessageRun",
        "(actor request: #currentActor) observation value",
    ),
    (
        "actorSenderBinding",
        "(ChangeJournalBinding default: nil) valueOfSender",
    ),
    (
        "arrayAsReadOnlyCopy",
        "(Array with: i with: (1/3)) asReadOnlyCopy",
    ),
    (
        "collectLocalGarbage",
        "RuntimeDiagnostics collectLocalGarbage",
    ),
    // Slice WS-Y3b's audit (ADR-037 B.2): the rows the suite froze most before it.
    ("objectIsReadOnly", "(Array new: 1) isReadOnly"),
    ("contextSender", "[ thisContext sender ] value"),
    ("contextMethod", "thisContext method"),
    ("contextReceiver", "thisContext receiver"),
    ("behaviorPackage", "Array package"),
    ("behaviorCategory", "Array category"),
    ("behaviorCategoryOf", "Behavior primCategoryOf: Array"),
    ("behaviorCommentOf", "Behavior primCommentOf: Array"),
    ("metaclassSoleInstance", "Array class soleInstance"),
    ("objectIsInRegion", "(Array new: 1) basicIsInRegion"),
    ("escapeSchemaFor", "ExceptionEscapeSchema for: Error"),
    ("methodHeader", "(Object >> #basicSize) header"),
    (
        "methodPrimitiveName",
        "(Object >> #basicSize) primitiveName",
    ),
    ("compiledBlockMethod", "block compiledBlock method"),
    (
        "valueIsAscii",
        "RuntimeDiagnostics isAscii: (String new: 3 withAll: $a)",
    ),
    ("globalIncludesKey", "Smalltalk includesKey: #Array"),
    ("allocationDomainCurrent", "AllocationDomain current"),
    (
        "allocationDomainAdmits",
        "AllocationDomain admitsAllocation",
    ),
    ("clockWallMillis", "SystemClock wallMillis"),
    ("entropyBytes", "Random entropyBytes: 4"),
    ("transcriptFlush", "Transcript flush"),
    ("level0Mode", "RuntimeDiagnostics levelZeroMode"),
    ("scheduleStatus", "ScheduleScript status"),
    (
        "exceptionSignal",
        "[ Error new signal: 'probe' ] on: Error do: [ :e | e return: i ]",
    ),
    ("transactionIsActive", "Transaction isActive"),
    ("actorState", "actor state"),
    ("actorName", "actor name"),
    ("sharedSize", "ref size"),
    ("sharedMode", "ref mode"),
    ("futureValue", "fut value"),
    ("processEventCount", "Processor eventCount"),
    ("actorControlReference", "control reference"),
    ("dynamicBindingBind", "binding value: i during: [ i ]"),
    ("dynamicBindingUnbind", "binding value: i during: [ nil ]"),
    (
        "exceptionReturn",
        "[ Error new signal ] on: Error do: [ :e | e return: i ]",
    ),
    ("exceptionIsResumable", "Warning new isResumable"),
    ("exportProjectionFor", "ExportProjection for: Array"),
    ("methodBytecodes", "(Object >> #basicSize) bytecodes"),
    ("methodTemps", "(Object >> #basicSize) temps"),
    (
        "sharedControlReference",
        "(SharedStorage managedSize: 1 initial: 0) readWrite",
    ),
    ("attemptsSnapshot", "RuntimeDiagnostics attempts: 4"),
    ("actorsSnapshot", "RuntimeDiagnostics actors"),
    ("processesSnapshot", "RuntimeDiagnostics processes"),
    (
        "processAwaitEvent",
        "Processor awaitEventAfter: Processor eventCount + 1 forMillis: 0",
    ),
    // The host's line channel and journal are `manytalk mcp`'s: here each call reaches the row's
    // function and the host's refusal.
    (
        "stdioWriteLine",
        "[ SystemStdio primWriteLine: i printString ] on: Error do: [ :e | e return: i ]",
    ),
    (
        "fileAppend",
        "[ SystemJournal primAppend: 'p' line: i printString sync: 0 ] \
         on: Error do: [ :e | e return: i ]",
    ),
    (
        "sourcesCompare",
        "[ SystemJournal primCompare ] on: Error do: [ :e | e return: i ]",
    ),
    (
        "sourcesDiverged",
        "[ SystemSources primDiverged: nil texts: 0 ] on: Error do: [ :e | e return: i ]",
    ),
    (
        "transferState",
        "[ TransferReceiver basicNew state ] on: Error do: [ :e | e return: i ]",
    ),
    // TESSERA's rows (ADR-T01, table F): fresh arguments and captured values throughout, so that
    // what a row keeps or stores is an object of the process's own space.
    (
        "standInNew",
        "RemoteStandIn for: RemoteStandInFixture oid: (bytes copyFrom: 1 to: 16) timeline: i",
    ),
    (
        "residentNew",
        "(RemoteStandInFixture privateNewWithOid: (bytes copyFrom: 1 to: 16)) identityHash",
    ),
    (
        "standInOid",
        "(RemoteStandIn for: RemoteStandInFixture oid: (bytes copyFrom: 2 to: 17) timeline: 0) oid",
    ),
    (
        "standInTimeline",
        "(RemoteStandIn for: RemoteStandInFixture oid: (bytes copyFrom: 3 to: 18) \
             timeline: (2 raisedTo: 63) + i) timeline",
    ),
    ("floatIeeeBytes", "(i / 7.0) ieeeBytes"),
    (
        "floatFromIeeeBytes",
        "Float fromIeeeBytes: (bytes copyFrom: 5 to: 12)",
    ),
    ("sha384Digest", "Sha384 digest: (bytes copyFrom: 1 to: 40)"),
    ("byteArrayCopyFrom", "bytes copyFrom: 2 to: 30"),
    (
        "byteBufferReplaceFrom",
        "(ByteBuffer new: 24) replaceFrom: 3 to: 20 with: (bytes copyFrom: 1 to: 20) \
             startingAt: 2",
    ),
    ("blockCleanRefusal", "[ :x | x + i ] cleanRefusal"),
    (
        "blockCleanParts",
        "| s | s := Array with: i printString. [ :x | s at: x ] cleanParts",
    ),
    (
        "methodCleanBlockAtCopying",
        "| s p | s := Array with: i printString. p := [ :x | s at: x ] cleanParts. \
             ((p at: 1) cleanBlockAt: (p at: 2) copying: { Array with: i printString }) value: 1",
    ),
    ("clockContinuousMicros", "SystemClock continuousMicros"),
    (
        "trustVerify",
        "SystemTrust verify: (ByteArray new: 3373) of: (bytes copyFrom: 1 to: 9) \
             context: 'probe' asByteArray key: (ByteArray new: 1984) scheme: #composite",
    ),
];

/// The doit's objects the probes share: an actor recording into a shared log, a completed future,
/// a request's task, a dynamic binding, a long String that is no ASCII value (so that `at:` takes
/// the worker's positions, WS-K54), its bytes, a block, and a shared cell.
fn prelude() -> &'static str {
    "log := SharedStorage size: 4 initial: 0. \
     control := Actor spawn: ActorTestRecorder \
         with: (ActorSpec build: [ :spec | spec arguments: log ]). \
     actor := control reference. \
     fut := [ 3 ] future. fut value. \
     task := actor request: #currentActor. task observation value. \
     binding := DynamicBinding default: 7. \
     long := 'é' , (String new: 50 withAll: $a). \
     bytes := long asByteArray. \
     block := [ :x | x ]. \
     ref := SharedStorage size: 1 initial: 'x'. "
}

/// The measure of each probe: the live words a requested collection leaves before a round of a
/// hundred calls, after it and after a second round; the doit answers the two rounds' growths.
const MEASURE: &str = "probes collect: [ :p | | z a b | \
     RuntimeDiagnostics collectGarbage. z := RuntimeDiagnostics collections at: 4. \
     1 to: 100 do: [ :i | p value: i ]. \
     RuntimeDiagnostics collectGarbage. a := RuntimeDiagnostics collections at: 4. \
     1 to: 100 do: [ :i | p value: i ]. \
     RuntimeDiagnostics collectGarbage. b := RuntimeDiagnostics collections at: 4. \
     { a - z. b - a } ]";

/// The kernel image built from `corpus/` into a scratch directory once for every test of the file,
/// or `None` without a corpus (`forged_receivers.rs`' form).
fn kernel() -> Option<&'static Path> {
    static KERNEL: OnceLock<Option<PathBuf>> = OnceLock::new();
    KERNEL
        .get_or_init(|| {
            let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
            if !corpus.is_dir() {
                println!("skipped: no corpus directory");
                return None;
            }
            let dir = std::env::temp_dir()
                .join(format!("manytalk-young-space-audit-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let image = dir.join("kernel.mtimage");
            if common::kernel_from_check(&image) {
                return Some(image);
            }
            let built = common::manytalk_command()
                .args([
                    "build",
                    corpus.to_str().unwrap(),
                    "-o",
                    image.to_str().unwrap(),
                ])
                .env_remove("MANYTALK_GC_STRESS")
                .output()
                .expect("the manytalk binary runs");
            assert!(
                built.status.success(),
                "{}",
                String::from_utf8_lossy(&built.stderr)
            );
            Some(image)
        })
        .as_deref()
}

/// Runs `doit` on the image under the reference executor and answers its printed result.
fn run(image: &Path, doit: &str) -> String {
    let out = common::manytalk_command()
        .args(["run", "--reference", "--image", image.to_str().unwrap()])
        .args(["--eval", doit])
        .env_remove("MANYTALK_GC_STRESS")
        .output()
        .expect("the manytalk binary runs");
    assert!(
        out.status.success(),
        "the doit ran to its end: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .last()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// The pairs of Integers of a printed Array of pairs, `#(#(0 0) #(620 628))`.
fn pairs(printed: &str) -> Vec<(i64, i64)> {
    let numbers: Vec<i64> = printed
        .split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter(|word| !word.is_empty())
        .map(|word| word.parse().expect("an Integer"))
        .collect();
    numbers.chunks(2).map(|pair| (pair[0], pair[1])).collect()
}

#[test]
fn a_safe_rows_calls_keep_nothing_past_the_call() {
    let probed: BTreeSet<String> = SAFE_PROBES.iter().map(|(row, _)| row.to_string()).collect();
    assert_eq!(
        probed,
        of_class(EscapeClass::Safe),
        "every safe row has its probe, and every probe a safe row"
    );
    let Some(image) = kernel() else {
        return;
    };
    // The control (the last probe): a block that keeps what it makes, in the doit's own
    // collection, a hundred three-slot Arrays a round.
    let control = "keep add: (Array new: 3)";
    let mut doit = format!(
        "| log control actor fut task binding long bytes block ref keep probes | {} \
         keep := OrderedCollection new. probes := Array new: {}. ",
        prelude(),
        SAFE_PROBES.len() + 1
    );
    for (k, (_, probe)) in SAFE_PROBES
        .iter()
        .chain([&("control", control)])
        .enumerate()
    {
        doit.push_str(&format!("probes at: {} put: [ :i | {probe} ]. ", k + 1));
    }
    doit.push_str(MEASURE);
    let growth = pairs(&run(image, &doit));
    assert_eq!(growth.len(), SAFE_PROBES.len() + 1, "{growth:?}");
    let (control_first, control_second) = growth[SAFE_PROBES.len()];
    assert!(
        control_first >= 500 && control_second >= 500,
        "the reading sees what a probe keeps: {control_first}, {control_second} words"
    );
    // `contextSender` materialises a live frame of the doit's own the first time it reads its
    // sender — the measure's block, whose context the process keeps in its frame (its own
    // record, which the rule admits) —: a context once, in the first round, never again.
    let once = |row: &str| if row == "contextSender" { 32 } else { 0 };
    let kept: Vec<String> = SAFE_PROBES
        .iter()
        .zip(&growth)
        .filter(|((row, _), (first, second))| *first > once(row) || *second > 0)
        .map(|((row, _), (first, second))| format!("{row}: {first} and {second} words"))
        .collect();
    assert!(
        kept.is_empty(),
        "a safe row's calls left live words after the caller dropped everything: {kept:?}"
    );
}

/// The safe rows' probes under `--low-latency` with every check of the local space on (slice
/// WS-Y3; the brief's merge gates 2 and 3): local GC stress at every 7th local allocation,
/// poisoned lines, I1 over the Rust holders outside a local collection's roots and the hole check
/// at every local collection and domain end (`MANYTALK_LOCAL_VERIFY`), and the retention check
/// around every safe row's call (`MANYTALK_LOCAL_RETAIN=1`: no holder outside D.2's roots names
/// anew its receiver, an argument or an object the call allocated locally). The probes run as
/// above; the local space's counters (`MANYTALK_LOCAL_REPORT`) show objects allocated locally and
/// no violation.
#[test]
fn the_safe_rows_probes_keep_the_local_space_s_invariants() {
    let Some(image) = kernel() else {
        return;
    };
    let mut doit = format!(
        "| log control actor fut task binding long bytes block ref keep probes | {} \
         keep := OrderedCollection new. probes := Array new: {}. ",
        prelude(),
        SAFE_PROBES.len()
    );
    for (k, (_, probe)) in SAFE_PROBES.iter().enumerate() {
        doit.push_str(&format!("probes at: {} put: [ :i | {probe} ]. ", k + 1));
    }
    // Slice WS-Y3b's handovers under the same checks: a child (`childCreate`) and a scope's
    // fork (`scopeFork`) each handed a fresh read-only value, with the creator's dynamic binding
    // set to it (the bindings escape with the creation), the prelude's actor and one a round
    // closed again (`actorSpawn`, `actorClose`), a storage over a fresh String
    // (`sharedStorageCreate`) and a region (`regionCreate`), and the two creations of §15.12.1
    // (`actorCreateWith`, `actorCreateFrom`).
    doit.push_str(
        "probes do: [ :p | 1 to: 100 do: [ :i | p value: i ] ]. \
         1 to: 20 do: [ :i | | v | v := (Array with: i with: i printString) asReadOnlyCopy. \
             binding value: v during: [ \
                 ([ v first ] future value) = i ifFalse: [ ^ #childFailed ]. \
                 (TaskScope run: [ :scope | (scope fork: [ v size ]) value ]) = 2 \
                     ifFalse: [ ^ #forkFailed ] ]. \
             (Actor spawn: ActorTestRecorder \
                 with: (ActorSpec build: [ :spec | spec arguments: log ])) close. \
             SharedStorage size: 2 initial: i printString. \
             (Actor createWith: [ :it | it ] asSafeCallable arguments: { v }) control close. \
             (Actor createFrom: (TransferArgument root: v unit: \
                 (TransferUnit define: OwnedRegion create))) control close. \
             OwnedRegion create ]. \
         #done",
    );
    let report = image.with_file_name("probes-local.report");
    let _ = std::fs::remove_file(&report);
    let out = common::manytalk_command()
        .args([
            "run",
            "--reference",
            "--image",
            image.to_str().unwrap(),
            "--low-latency",
            "--eval",
            &doit,
        ])
        .env_remove("MANYTALK_GC_STRESS")
        .env("MANYTALK_LOCAL_STRESS", "7")
        .env("MANYTALK_LOCAL_POISON", "1")
        .env("MANYTALK_LOCAL_VERIFY", "1")
        .env("MANYTALK_LOCAL_RETAIN", "1")
        .env("MANYTALK_LOCAL_REPORT", &report)
        .output()
        .expect("the manytalk binary runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("#done"),
        "the probes ran to their end: {}{stderr}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        !stderr.contains("I1 violation"),
        "the checks found no violation: {stderr}"
    );
    let counts = std::fs::read_to_string(&report).expect("the local space's counters");
    let count = |key: &str| -> u64 {
        counts
            .split_whitespace()
            .find_map(|word| word.strip_prefix(&format!("{key}=")))
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{key} in {counts}"))
    };
    assert_eq!(count("violations"), 0, "{counts}");
    assert!(
        count("objects") > 1000 && count("collections") > 100,
        "the probes allocated locally and collected: {counts}"
    );
}

#[test]
fn an_escape_args_rows_argument_reaches_another_domain_as_itself() {
    assert_eq!(
        of_class(EscapeClass::EscapeArgs),
        BTreeSet::from(["actorSend".to_owned(), "sharedAtPut".to_owned()]),
        "the rows this test reads"
    );
    let Some(image) = kernel() else {
        return;
    };
    // `sharedAtPut`: a child process reads the very String from the cell; `actorSend`: the actor's
    // turn stores the very String it was sent into its log. Then a hundred of each stay live in the
    // other domain's keeping after the sender dropped them: three words each.
    let doit = "| cells log actor s1 s2 shared sent z a b | \
        cells := SharedStorage size: 100 initial: nil. \
        log := SharedStorage size: 102 initial: 0. \
        actor := (Actor spawn: ActorTestRecorder \
            with: (ActorSpec build: [ :spec | spec arguments: log ])) reference. \
        s1 := 'shared' , 0 printString. \
        cells at: 1 put: s1. \
        shared := ([ cells at: 1 ] future value) == s1. \
        s2 := 'sent' , 0 printString. \
        (actor request: #note: with: s2) observation value. \
        sent := (log at: 2) == s2. \
        RuntimeDiagnostics collectGarbage. z := RuntimeDiagnostics collections at: 4. \
        1 to: 100 do: [ :i | cells at: i put: ('shared' , i printString) ]. \
        RuntimeDiagnostics collectGarbage. a := RuntimeDiagnostics collections at: 4. \
        1 to: 100 do: [ :i | \
            (actor request: #note: with: ('sent' , i printString)) observation value ]. \
        RuntimeDiagnostics collectGarbage. b := RuntimeDiagnostics collections at: 4. \
        { shared. sent. a - z. b - a }";
    let printed = run(image, doit);
    assert!(
        printed.starts_with("#(true true "),
        "the argument reached the other domain as itself: {printed}"
    );
    let kept = pairs(&printed);
    assert!(
        kept.len() == 1 && kept[0].0 >= 300 && kept[0].1 >= 300,
        "the other domain keeps what it was handed: {printed}"
    );
}

#[test]
fn stdio_read_line_reaches_the_hosts_read_through_the_line_channel() {
    // `stdioReadLine`'s probe under `run` stops at the host's refusal: the line channel is
    // `manytalk mcp`'s serving process's alone (slice WS-MC1b). Here a hundred lines, none of them
    // JSON, each read by that process through the row's whole path — the host's read and the
    // ByteArray it answers (`Host::net_operation`) — and answered with a parse error, then the end
    // of the input, which stops the command.
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    let Some(image) = kernel() else {
        return;
    };
    let mut child = common::manytalk_command()
        .args(["mcp", "--image", image.to_str().unwrap()])
        .env_remove("MANYTALK_GC_STRESS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the manytalk binary runs");
    let mut stdin = child.stdin.take().expect("its input");
    for k in 0..100 {
        writeln!(stdin, "line {k} is no JSON").expect("the line is written");
    }
    drop(stdin);
    let stdout = BufReader::new(child.stdout.take().expect("its output"));
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in stdout.lines().map_while(Result::ok) {
            let _ = send.send(line);
        }
    });
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut parse_errors = 0;
    while let Ok(line) = lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        if line.contains("-32700") {
            parse_errors += 1;
        }
    }
    // The output's end comes with the command's; its exit is waited for a little longer.
    let stop = Instant::now() + Duration::from_secs(30);
    let mut ended = false;
    while Instant::now() < stop {
        if child.try_wait().ok().flatten().is_some() {
            ended = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if !ended {
        let _ = child.kill();
    }
    let _ = child.wait();
    assert_eq!(parse_errors, 100, "every line was read and answered");
    assert!(ended, "the end of the input stopped the command");
}

/// ADR-037 A.3 (the review RV-Y3's F1): space 3's carved words count against the ceiling with the
/// active space's. Twenty futures each keep 450 local Arrays of 1 000 slots (3.6 MB a domain,
/// parked between yields) while the doit keeps twenty Arrays of 100 000 slots and allocates on;
/// at a 64 MiB ceiling the local spaces and the global live data passed the to-space's
/// reservation together, and the stop's copy aborted the process ("to-space holds at most the
/// live data plus chunk tails", exit 134). With the collection in place of the doit's arrays the
/// switch ran past `--heap-limit` silently. Now both end as without the switch: an orderly out of
/// memory, exit 1.
#[test]
fn the_ceiling_counts_the_local_spaces() {
    let Some(image) = kernel() else {
        return;
    };
    let futures = "futures := (1 to: 20) collect: [ :k | [ | a | a := Array new: 450. \
                   1 to: 450 do: [ :i | a at: i put: (Array new: 1000) ]. \
                   1 to: 50 do: [ :j | Processor yield ]. a size ] future ]. \
                   1 to: 10 do: [ :j | Processor yield ]. ";
    let doits = [
        format!(
            "| futures keep | {futures} keep := (1 to: 20) collect: [ :i | Array new: 100000 ]. \
             1 to: 20000 do: [ :i | Array new: 5000 ]. \
             (futures inject: 0 into: [ :s :f | s + f value ]) + keep size"
        ),
        format!(
            "| futures | {futures} RuntimeDiagnostics collectGarbage. \
             futures inject: 0 into: [ :s :f | s + f value ]"
        ),
    ];
    for doit in &doits {
        for switch in [None, Some("--low-latency")] {
            let mut command = common::manytalk_command();
            command.args([
                "run",
                "--reference",
                "--image",
                image.to_str().unwrap(),
                "--heap-limit",
                "64M",
            ]);
            command.args(switch);
            let out = command
                .args(["--eval", doit])
                .env_remove("MANYTALK_GC_STRESS")
                .output()
                .expect("the manytalk binary runs");
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(
                out.status.code(),
                Some(1),
                "{switch:?}: an orderly failure past the ceiling: {}{stderr}",
                String::from_utf8_lossy(&out.stdout)
            );
            assert!(
                !stderr.contains("to-space holds"),
                "{switch:?}: no copy past the to-space: {stderr}"
            );
        }
    }
}
