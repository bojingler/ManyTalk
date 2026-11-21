//! The frozen code region's census (ADR-033 stage C, the administrator's decision D133; slice
//! WS-Z5): a measuring tool on the prototype's branch, never shipped. It loads an image, walks
//! every object the load placed, and reports
//!
//! - the image's bytes and objects by class, H1 tag and format;
//! - what each slot of a compiled method or block refers to, by its role (header slot or literal),
//!   by the target's class and tag;
//! - the frozen set under the rule the design names (code, the objects only code reaches that are
//!   immutable by tag, every Symbol, `nil`, `true` and `false`), its bytes by class;
//! - the frozen objects' slots that point out of the set (the outward list), by the target's
//!   class; the slots of objects outside the set that point into it, by the holder's class.
//!
//! `cargo run --release -p mt-boot --example frozen_census -- <image> [--tsv <dir>]`

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use mt_boot::{ImageView, open_image};
use mt_bytecode::layout::{block, method};
use mt_core::layout::{special_objects, well_known_classes};
use mt_core::{Format, Header0, Header1, Oop};

/// One object of the loaded heap.
struct Obj {
    oop: Oop,
    class: u32,
    format: Format,
    words: usize,
    tag: u32,
    completed: bool,
    value: bool,
    /// The word index of the first body word and the number of oop slots (0 for byte and word
    /// objects).
    body: usize,
    slots: usize,
}

#[derive(Default, Clone, Copy)]
struct Tally {
    objects: u64,
    words: u64,
}

impl Tally {
    fn add(&mut self, words: usize) {
        self.objects += 1;
        self.words += words as u64;
    }
}

fn mib(words: u64) -> f64 {
    words as f64 * 8.0 / 1_048_576.0
}

fn main() {
    let mut args = std::env::args().skip(1);
    let image = PathBuf::from(
        args.next()
            .expect("usage: frozen_census <image> [--tsv <dir>]"),
    );
    let mut tsv: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        if a == "--tsv" {
            tsv = args.next().map(PathBuf::from);
        }
    }
    let opened = open_image(&image).expect("the image opens");
    let heap = &opened.heap;
    let view = ImageView::new(heap).expect("an image view");
    let base = heap.base();
    let words = heap.raw_words();
    let chunks = heap.chunks();

    // The walk: every object of every chunk, in address order.
    let mut objs: Vec<Obj> = Vec::new();
    for c in &chunks {
        let mut i = c.start;
        while i < c.top {
            let h0 = Header0::from_raw(words[i]);
            let h1 = Header1::from_raw(words[i + 1]);
            let format = h0.live_format().expect("a valid header");
            let (body, len) = if h0.overflow_length() {
                (i + 3, words[i + 2] as usize)
            } else {
                (i + 2, h0.size() as usize)
            };
            let body_words = match format {
                Format::Bytes => len.div_ceil(8),
                _ => len,
            };
            let total = (body - i) + body_words;
            objs.push(Obj {
                oop: Oop::from_raw(base + 8 * i as u64),
                class: h0.class_index().get(),
                format,
                words: total,
                tag: h1.tag().0,
                completed: h0.completed(),
                value: matches!(h0.branch(), mt_core::Branch::Value),
                body,
                slots: if format.holds_oops() { len } else { 0 },
            });
            i += total;
        }
    }
    let index: HashMap<u64, usize> = objs
        .iter()
        .enumerate()
        .map(|(k, o)| (o.oop.raw(), k))
        .collect();
    let slot = |o: &Obj, s: usize| Oop::from_raw(words[o.body + s]);
    let target = |oop: Oop| -> Option<usize> {
        if oop.is_reference() {
            index.get(&oop.raw()).copied()
        } else {
            None
        }
    };

    // Class names by class index.
    let mut names: HashMap<u32, String> = HashMap::new();
    for (ci, record) in heap.classes().iter() {
        let name = view
            .class_name(record.class_object)
            .unwrap_or_else(|| format!("#{}", ci.get()));
        names.insert(ci.get(), name);
    }
    let name = |c: u32| names.get(&c).cloned().unwrap_or_else(|| format!("#{c}"));
    let wk = |k: usize| -> u32 {
        let classes = view.special(special_objects::WELL_KNOWN_CLASSES);
        let class = heap.slot(classes, k);
        (0..)
            .zip(heap.classes().iter())
            .find(|(_, (_, r))| r.class_object == class)
            .map(|(_, (ci, _))| ci.get())
            .expect("a well-known class in the class table")
    };
    let (cm, cb, sym) = (
        wk(well_known_classes::COMPILED_METHOD),
        wk(well_known_classes::COMPILED_BLOCK),
        wk(well_known_classes::SYMBOL),
    );

    let total_words: u64 = objs.iter().map(|o| o.words as u64).sum();
    println!(
        "image {}: {} objects, {} words ({:.2} MiB) in {} chunks; base {:#x}",
        image.display(),
        objs.len(),
        total_words,
        mib(total_words),
        chunks.len(),
        base
    );

    // 1. By class (and tag), largest first.
    let mut by_class: BTreeMap<(String, u32), Tally> = BTreeMap::new();
    let mut by_tag: BTreeMap<u32, Tally> = BTreeMap::new();
    let mut by_format: BTreeMap<String, Tally> = BTreeMap::new();
    for o in &objs {
        by_class
            .entry((name(o.class), o.tag.min(2)))
            .or_default()
            .add(o.words);
        by_tag.entry(o.tag.min(2)).or_default().add(o.words);
        by_format
            .entry(format!("{:?}", o.format))
            .or_default()
            .add(o.words);
    }
    println!("\n## By H1 tag (0 runtime, 1 immutable, 2 = any subdivision or region 0)");
    for (t, v) in &by_tag {
        println!("tag {t}\t{}\t{:.3} MiB", v.objects, mib(v.words));
    }
    println!("\n## By format");
    for (f, v) in &by_format {
        println!("{f}\t{}\t{:.3} MiB", v.objects, mib(v.words));
    }
    println!("\n## By class and tag, largest 40");
    let mut rows: Vec<_> = by_class.iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.words));
    for ((c, t), v) in rows.iter().take(40) {
        println!("{c}\ttag {t}\t{}\t{:.3} MiB", v.objects, mib(v.words));
    }

    // 2. What the code objects' slots refer to, by role.
    let role = |is_method: bool, s: usize| -> &'static str {
        if s >= method::LITERALS_START {
            return "literal";
        }
        if is_method {
            match s {
                method::NUM_ARGS => "numArgs",
                method::NUM_TEMPS => "numTemps",
                method::MAX_STACK => "maxStack",
                method::SELECTOR => "selector",
                method::CLASS => "class",
                method::PRIMITIVE => "primitive",
                method::BYTECODES => "bytecodes",
                method::TEMPS => "temps",
                method::PRAGMAS => "pragmas",
                method::SOURCE => "source",
                method::CATEGORY => "category",
                _ => "?",
            }
        } else {
            match s {
                block::NUM_ARGS => "numArgs",
                block::NUM_TEMPS => "numTemps",
                block::MAX_STACK => "maxStack",
                block::HOME_METHOD => "homeMethod",
                block::HOME_DEPTH => "homeDepth",
                block::CONTAINS_NLR => "containsNlr",
                block::BYTECODES => "bytecodes",
                block::TEMPS => "temps",
                block::MANIFEST => "manifest",
                block::SOURCE => "source",
                block::RESERVED => "reserved",
                _ => "?",
            }
        }
    };
    let describe = |oop: Oop| -> (String, u32) {
        match target(oop) {
            Some(k) => (name(objs[k].class), objs[k].tag.min(2)),
            None if oop.is_reference() => ("<outside the heap>".into(), 9),
            None => (format!("<{:?}>", oop.kind()), 9),
        }
    };
    let mut roles: BTreeMap<(&str, &str, String, u32), u64> = BTreeMap::new();
    for o in &objs {
        if o.class == cm || o.class == cb {
            let is_method = o.class == cm;
            for s in 0..o.slots {
                let (c, t) = describe(slot(o, s));
                *roles
                    .entry((
                        if is_method { "method" } else { "block" },
                        role(is_method, s),
                        c,
                        t,
                    ))
                    .or_default() += 1;
            }
        }
    }
    println!("\n## The code objects' slots by role: target class, tag, count");
    for ((kind, r, c, t), n) in &roles {
        println!("{kind}\t{r}\t{c}\ttag {t}\t{n}");
    }

    // 3. The frozen set (the design's rule, ADR-033 stage C).
    //
    // - Code: every CompiledMethod and CompiledBlock; every Symbol; `nil`, `true` and `false`.
    // - From a code object's header slots TEMPS, PRAGMAS, PRIMITIVE, MANIFEST and a block's
    //   SOURCE: the target, and recursively the identity objects of tag 0 or 1 it holds (the
    //   temporaries' pairs, the pragmas' argument arrays): the code's inner objects, which only
    //   the lowering writes, before the method exists for anyone else.
    // - From a code object's literal slots: a completed value, or a read-only identity object (tag
    //   1) that is no binding (the globals' and every class's class-variable bindings are rebound
    //   in place by code modification, `rebind`), recursively by the same rule (nested literal
    //   arrays).
    // - From any frozen object: a completed value (§1.3: never written after completion).
    // With `--all-values` every completed value of the image is a seed as well (the variant).
    let all_values = std::env::args().any(|a| a == "--all-values");
    let special = view.special_objects();
    let nil = heap.nil();
    let tru = heap.slot(special, special_objects::TRUE);
    let fal = heap.slot(special, special_objects::FALSE);
    let mut bindings: std::collections::HashSet<u64> = std::collections::HashSet::new();
    {
        let globals = view.special(special_objects::GLOBALS);
        if let Some(array) = view.slot(globals, mt_core::layout::globals_table::BINDINGS) {
            for b in view.slots(array) {
                if b.is_reference() {
                    bindings.insert(b.raw());
                }
            }
        }
        for (_, record) in heap.classes().iter() {
            for b in view.class_variable_bindings(record.class_object) {
                if b.is_reference() {
                    bindings.insert(b.raw());
                }
            }
        }
    }
    println!(
        "\n## Bindings excluded (globals and class variables): {}",
        bindings.len()
    );
    let is_code = |k: usize| objs[k].class == cm || objs[k].class == cb;
    let is_value = |k: usize| objs[k].value && objs[k].completed;
    let mut frozen = vec![false; objs.len()];
    // (object, inner): `inner` when reached through a header slot's chain.
    let mut stack: Vec<(usize, bool)> = Vec::new();
    for (k, o) in objs.iter().enumerate() {
        if is_code(k) || o.class == sym || [nil, tru, fal].contains(&o.oop) {
            frozen[k] = true;
            stack.push((k, false));
        }
    }
    let mut via: BTreeMap<&str, Tally> = BTreeMap::new();
    // With `--all-values` every completed value is seeded after the code's closure (G.1), so that
    // the arms a code object's paths decide do not depend on the walk's order.
    let mut values_seeded = !all_values;
    loop {
        let Some((k, inner)) = stack.pop() else {
            if values_seeded {
                break;
            }
            values_seeded = true;
            for (k, f) in frozen.iter_mut().enumerate() {
                if is_value(k) && !*f {
                    *f = true;
                    stack.push((k, false));
                }
            }
            continue;
        };
        let o = &objs[k];
        let code = is_code(k);
        for s in 0..o.slots {
            let Some(t) = target(slot(o, s)) else {
                continue;
            };
            if frozen[t] {
                continue;
            }
            let ot = &objs[t];
            let header_inner = code
                && s < method::LITERALS_START
                && matches!(
                    role(o.class == cm, s),
                    "temps" | "pragmas" | "primitive" | "manifest" | "source"
                );
            let literal = code && s >= method::LITERALS_START;
            let class_ok = |names: &[&str]| names.iter().any(|n| name(ot.class) == *n);
            let take = if is_value(t) {
                Some("a completed value")
            } else if (header_inner || inner)
                && !ot.value
                && ot.tag <= 1
                && !bindings.contains(&ot.oop.raw())
                && class_ok(&["Array", "CaptureManifest"])
            {
                Some("a code object's inner identity object")
            } else if literal
                && !ot.value
                && ot.tag == 1
                && !bindings.contains(&ot.oop.raw())
                && class_ok(&["Array", "CapturePlan"])
            {
                Some("a read-only literal identity object")
            } else {
                None
            };
            if let Some(why) = take {
                frozen[t] = true;
                via.entry(why).or_default().add(ot.words);
                stack.push((t, header_inner || inner || literal));
            }
        }
    }
    println!("\n## Reached beyond the seeds, by the rule's arm");
    for (why, v) in &via {
        println!("{why}\t{}\t{:.3} MiB", v.objects, mib(v.words));
    }
    // The inner tag-0 objects must be reached from code alone: an inner object some other
    // holder refers to is reported (it would be an inward pointer to a runtime object).
    let mut frozen_by_class: BTreeMap<(String, u32), Tally> = BTreeMap::new();
    let mut fz = Tally::default();
    for (k, o) in objs.iter().enumerate() {
        if frozen[k] {
            fz.add(o.words);
            frozen_by_class
                .entry((name(o.class), o.tag.min(2)))
                .or_default()
                .add(o.words);
        }
    }
    println!(
        "\n## The frozen set: {} objects, {} words, {:.3} MiB ({:.1} % of the image's words)",
        fz.objects,
        fz.words,
        mib(fz.words),
        100.0 * fz.words as f64 / total_words as f64
    );
    let mut rows: Vec<_> = frozen_by_class.iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.words));
    for ((c, t), v) in &rows {
        println!("{c}\ttag {t}\t{}\t{:.3} MiB", v.objects, mib(v.words));
    }

    // 4. Outward slots of frozen objects, by the target's class; inward slots of the others, by
    // the holder's class.
    let mut outward: BTreeMap<(String, u32), u64> = BTreeMap::new();
    let mut outward_holders: BTreeMap<String, u64> = BTreeMap::new();
    let mut outward_targets = std::collections::HashSet::new();
    let mut inward: BTreeMap<(String, u32), u64> = BTreeMap::new();
    let mut inward_targets: BTreeMap<String, u64> = BTreeMap::new();
    let (mut n_out, mut n_in, mut n_inside) = (0u64, 0u64, 0u64);
    let mut frozen_slots = 0u64;
    let mut immediates_in_frozen = 0u64;
    for (k, o) in objs.iter().enumerate() {
        for s in 0..o.slots {
            let v = slot(o, s);
            let t = target(v);
            if frozen[k] {
                frozen_slots += 1;
            }
            match (frozen[k], t) {
                (true, Some(t)) if !frozen[t] => {
                    n_out += 1;
                    outward_targets.insert(t);
                    *outward
                        .entry((name(objs[t].class), objs[t].tag.min(2)))
                        .or_default() += 1;
                    *outward_holders.entry(name(o.class)).or_default() += 1;
                }
                (true, Some(_)) => n_inside += 1,
                (true, None) => immediates_in_frozen += 1,
                (false, Some(t)) if frozen[t] => {
                    n_in += 1;
                    *inward.entry((name(o.class), o.tag.min(2))).or_default() += 1;
                    *inward_targets.entry(name(objs[t].class)).or_default() += 1;
                }
                _ => {}
            }
        }
    }
    println!(
        "\n## The frozen set's slots: {frozen_slots} oop slots; {n_inside} into the set, \
         {immediates_in_frozen} immediates, {n_out} outward to {} distinct objects",
        outward_targets.len()
    );
    println!("\n### Outward slots by the target's class and tag");
    let mut rows: Vec<_> = outward.iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(*r.1));
    for ((c, t), n) in &rows {
        println!("{c}\ttag {t}\t{n}");
    }
    println!("\n### Outward slots by the holder's class");
    for (c, n) in &outward_holders {
        println!("{c}\t{n}");
    }
    println!("\n### Inward slots ({n_in}) by the holder's class and tag");
    let mut rows: Vec<_> = inward.iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(*r.1));
    for ((c, t), n) in rows.iter().take(40) {
        println!("{c}\ttag {t}\t{n}");
    }
    println!("\n### Inward slots by the target's class");
    let mut rows: Vec<_> = inward_targets.iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(*r.1));
    for (c, n) in rows.iter().take(20) {
        println!("{c}\t{n}");
    }

    // 5. Inner runtime-protected objects referred to from outside the set (each would be an
    // inward pointer whose holder could hand the object to a writer).
    let mut shared_inner: BTreeMap<(String, String), u64> = BTreeMap::new();
    for (k, o) in objs.iter().enumerate() {
        if frozen[k] {
            continue;
        }
        for s in 0..o.slots {
            if let Some(t) = target(slot(o, s))
                && frozen[t]
                && objs[t].tag == 0
            {
                *shared_inner
                    .entry((name(o.class), name(objs[t].class)))
                    .or_default() += 1;
            }
        }
    }
    println!("\n### Frozen tag-0 objects referred to from outside the set: holder, target, count");
    for ((h, t), n) in &shared_inner {
        println!("{h}\t{t}\t{n}");
    }

    // 6. Frozen objects with an ID (HAS_ID in H0) and the frozen value objects' completion.
    let with_id = objs
        .iter()
        .enumerate()
        .filter(|(k, o)| {
            frozen[*k] && Header0::from_raw(words[(o.oop.raw() - base) as usize / 8]).has_id()
        })
        .count();
    let values = objs
        .iter()
        .enumerate()
        .filter(|(k, o)| frozen[*k] && o.value)
        .count();
    let incomplete_values = objs
        .iter()
        .enumerate()
        .filter(|(k, o)| frozen[*k] && o.value && !o.completed)
        .count();
    println!(
        "\n## Frozen objects with an ID: {with_id}; value-branch objects: {values}, of them not \
         completed: {incomplete_values}"
    );

    if let Some(dir) = tsv {
        std::fs::create_dir_all(&dir).expect("the TSV directory");
        let mut out = String::from("class\ttag\tobjects\twords\tfrozen_objects\tfrozen_words\n");
        let mut all: BTreeMap<(String, u32), (Tally, Tally)> = BTreeMap::new();
        for (k, o) in objs.iter().enumerate() {
            let e = all.entry((name(o.class), o.tag.min(2))).or_default();
            e.0.add(o.words);
            if frozen[k] {
                e.1.add(o.words);
            }
        }
        for ((c, t), (a, f)) in &all {
            out.push_str(&format!(
                "{c}\t{t}\t{}\t{}\t{}\t{}\n",
                a.objects, a.words, f.objects, f.words
            ));
        }
        std::fs::write(dir.join("by_class.tsv"), out).expect("by_class.tsv");
    }
}
