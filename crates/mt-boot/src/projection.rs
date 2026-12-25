//! Export projections (ADR-016 §3; ADR-004 amendment): the vocabulary, the complete validation
//! of a declaration when its class is established, and the built-in projections of the kernel
//! collections and streams.
//!
//! A projection is class-header data, like an escape schema:
//!
//! ```text
//! #exportProjection : { #fields : { #source : #immutableText, #errors : #projection },
//!                       #limits : { #depth : 32, #nodes : 20000, #bytes : 1048576 } }
//! ```
//!
//! [`validate_projection`] accepts a declaration only when it is complete and sound (§19.11.3
//! applied to projections): no key besides `#fields` and `#limits`; every field named once and
//! naming a stored instance variable of the class (its own or inherited); every kind in
//! [`REPRESENTATION_KINDS`]; every limit named once, one of [`PROJECTION_LIMITS`], and within
//! its range. A rejected declaration establishes nothing. The boot plan reports the problems as
//! `BootErrorKind::Projection`; a run-time definition refuses the definition.
//!
//! The kernel projections ([`KERNEL_PROJECTIONS`], ADR-016's first open question decided with
//! the slice) are provided by the trusted encoder: the lowering gives each of these classes an
//! `ExportProjection` whose `kernel` slot names the built-in extraction
//! (`mt_core::layout::export_projection::KERNEL_KINDS`), and a class of the table may not
//! declare one of its own. `Interval` needs none: it is a reference-free value, encoded as
//! itself. `CollectStream` and `SelectStream` have none: their state is a source stream and a
//! block, and a block is never described.

use mt_syntax::tonel::ExportProjectionDecl;

pub use mt_core::layout::exception_escape_schema::REPRESENTATION_KINDS;

/// The limits a projection may declare, with their inclusive ranges: `#depth` (levels of nested
/// descriptions; the encoder recurses natively), `#nodes` (descriptions, encoded fields and
/// elements, and the fields of the distinct values among them), `#bytes` (the contents of the
/// distinct texts, byte sequences, characters and numbers, a number's bits eight to a byte; §1.4),
/// `#sequenceLength` (elements of one sequence).
pub const PROJECTION_LIMITS: [(&str, i64, i64); 4] = [
    ("depth", 1, 64),
    ("nodes", 1, 1 << 20),
    ("bytes", 1, 1 << 30),
    ("sequenceLength", 1, 1 << 20),
];

/// The built-in projections: class name → extraction (`ExportProjection >> kernel`).
pub const KERNEL_PROJECTIONS: [(&str, &str); 11] = [
    ("Array", "indexed"),
    ("OrderedCollection", "ordered"),
    ("Set", "set"),
    ("IdentitySet", "set"),
    ("Dictionary", "dictionary"),
    ("IdentityDictionary", "dictionary"),
    ("StringBuilder", "text"),
    ("ByteBuffer", "bytes"),
    ("ReadStream", "stream"),
    ("WriteStream", "stream"),
    ("ReadWriteStream", "stream"),
];

/// The instance variables of the corpus class `ExportProjection`, in the order of
/// `mt_core::layout::export_projection`.
pub const EXPORT_PROJECTION_SLOTS: [&str; 8] = [
    "projectedClass",
    "version",
    "fields",
    "kernel",
    "depthLimit",
    "nodeLimit",
    "byteLimit",
    "sequenceLimit",
];

/// The projection version written into every established projection.
pub const EXPORT_PROJECTION_VERSION: i64 = 1;

/// The built-in extraction of a kernel class, or `None`.
pub fn kernel_projection_of(class_name: &str) -> Option<&'static str> {
    KERNEL_PROJECTIONS
        .iter()
        .find(|(name, _)| *name == class_name)
        .map(|(_, kind)| *kind)
}

/// The problems of `decl`, declared by the class `class_name` whose instances store the named
/// slots `layout` (inherited first); empty when the projection may be established.
pub fn validate_projection(
    class_name: &str,
    layout: &[String],
    decl: &ExportProjectionDecl,
) -> Vec<String> {
    let extra: Vec<&str> = decl.extra.iter().map(|(key, _)| key.as_str()).collect();
    validate_projection_parts(class_name, layout, &decl.fields, &decl.limits, &extra)
}

/// [`validate_projection`] over the parts of a declaration (the run-time definition reads them
/// from Symbols and SmallIntegers).
pub fn validate_projection_parts(
    class_name: &str,
    layout: &[String],
    fields: &[(String, String)],
    limits: &[(String, i64)],
    extra: &[&str],
) -> Vec<String> {
    let mut problems = Vec::new();
    if kernel_projection_of(class_name).is_some() {
        problems.push(format!(
            "{class_name} has a built-in kernel projection and cannot declare #exportProjection"
        ));
    }
    for key in extra {
        problems.push(format!(
            "#exportProjection of {class_name} has the unknown key #{key} (only #fields and #limits)"
        ));
    }
    for (k, (field, kind)) in fields.iter().enumerate() {
        if fields[..k].iter().any(|(earlier, _)| earlier == field) {
            problems.push(format!(
                "#exportProjection of {class_name} names the field {field} twice"
            ));
        }
        if !layout.iter().any(|slot| slot == field) {
            problems.push(format!(
                "#exportProjection of {class_name} names the field {field}, which is not an instance variable"
            ));
        }
        if !REPRESENTATION_KINDS.contains(&kind.as_str()) {
            problems.push(format!(
                "#exportProjection of {class_name} declares {field} with the unsupported kind #{kind} (one of {})",
                kinds_list()
            ));
        }
    }
    for (k, (name, value)) in limits.iter().enumerate() {
        if limits[..k].iter().any(|(earlier, _)| earlier == name) {
            problems.push(format!(
                "#exportProjection of {class_name} gives the limit #{name} twice"
            ));
        }
        match PROJECTION_LIMITS.iter().find(|(known, _, _)| known == name) {
            None => problems.push(format!(
                "#exportProjection of {class_name} has the unknown limit #{name} (#depth, #nodes, #bytes or #sequenceLength)"
            )),
            Some((_, low, high)) if value < low || value > high => problems.push(format!(
                "#exportProjection of {class_name} limits #{name} to {value}, outside {low}..{high}"
            )),
            Some(_) => {}
        }
    }
    problems
}

/// The problems of an escape schema's field kinds (§19.11.3: "representation kinds ... are
/// supported"; §19.11.4: "unsupported representation kinds are rejected at schema
/// establishment").
pub fn validate_schema_kinds(class_name: &str, fields: &[(String, String)]) -> Vec<String> {
    fields
        .iter()
        .filter(|(_, kind)| !REPRESENTATION_KINDS.contains(&kind.as_str()))
        .map(|(field, kind)| {
            format!(
                "escape schema of {class_name} declares {field} with the unsupported kind #{kind} (one of {})",
                kinds_list()
            )
        })
        .collect()
}

fn kinds_list() -> String {
    REPRESENTATION_KINDS
        .iter()
        .map(|k| format!("#{k}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(fields: &[(&str, &str)], limits: &[(&str, i64)]) -> ExportProjectionDecl {
        ExportProjectionDecl {
            fields: fields
                .iter()
                .map(|(f, k)| (f.to_string(), k.to_string()))
                .collect(),
            limits: limits.iter().map(|(n, v)| (n.to_string(), *v)).collect(),
            extra: Vec::new(),
        }
    }

    fn layout(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_complete_declaration_is_accepted() {
        let report = layout(&["source", "errors", "tree", "scratch"]);
        let ok = decl(
            &[
                ("source", "immutableText"),
                ("errors", "projection"),
                ("tree", "described"),
            ],
            &[("depth", 32), ("nodes", 20_000), ("bytes", 1 << 20)],
        );
        assert!(validate_projection("ParseReport", &report, &ok).is_empty());
        assert!(validate_projection("ParseReport", &report, &decl(&[], &[])).is_empty());
        assert!(validate_schema_kinds("F", &[("a".into(), "projection".into())]).is_empty());
    }

    #[test]
    fn every_problem_is_named() {
        let report = layout(&["source", "errors"]);
        let mut bad = decl(
            &[
                ("source", "immutableText"),
                ("source", "scalar"),
                ("ghost", "projection"),
                ("errors", "serializer"),
            ],
            &[("depth", 0), ("depth", 3), ("nodes", 1 << 21), ("width", 4)],
        );
        bad.extra
            .push(("tag".into(), mt_syntax::tonel::StonValue::Nil));
        let problems = validate_projection("Report", &report, &bad);
        for expected in [
            "unknown key #tag",
            "names the field source twice",
            "names the field ghost, which is not an instance variable",
            "declares errors with the unsupported kind #serializer",
            "limits #depth to 0, outside 1..64",
            "gives the limit #depth twice",
            "limits #nodes to 2097152",
            "unknown limit #width",
        ] {
            assert!(
                problems.iter().any(|p| p.contains(expected)),
                "{expected:?} missing from {problems:#?}"
            );
        }
        assert_eq!(problems.len(), 8, "{problems:#?}");
        let kernel = validate_projection("OrderedCollection", &layout(&["array"]), &decl(&[], &[]));
        assert_eq!(kernel.len(), 1);
        assert!(kernel[0].contains("built-in kernel projection"));
        let schema = validate_schema_kinds("F", &[("a".into(), "printString".into())]);
        assert_eq!(schema.len(), 1);
        assert!(schema[0].contains("unsupported kind #printString"));
    }

    #[test]
    fn the_kernel_table_names_known_extractions() {
        use mt_core::layout::export_projection::KERNEL_KINDS;
        for (class, kind) in KERNEL_PROJECTIONS {
            assert!(KERNEL_KINDS.contains(&kind), "{class}: {kind}");
            assert_eq!(kernel_projection_of(class), Some(kind));
        }
        assert_eq!(kernel_projection_of("Interval"), None);
        assert_eq!(kernel_projection_of("CollectStream"), None);
        // The slot names follow the runtime layout.
        use mt_core::layout::export_projection as ep;
        let at = |name: &str| EXPORT_PROJECTION_SLOTS.iter().position(|n| *n == name);
        assert_eq!(at("projectedClass"), Some(ep::PROJECTED_CLASS));
        assert_eq!(at("version"), Some(ep::VERSION));
        assert_eq!(at("fields"), Some(ep::FIELDS));
        assert_eq!(at("kernel"), Some(ep::KERNEL));
        assert_eq!(at("depthLimit"), Some(ep::DEPTH_LIMIT));
        assert_eq!(at("nodeLimit"), Some(ep::NODE_LIMIT));
        assert_eq!(at("byteLimit"), Some(ep::BYTE_LIMIT));
        assert_eq!(at("sequenceLimit"), Some(ep::SEQUENCE_LIMIT));
        assert_eq!(EXPORT_PROJECTION_SLOTS.len(), ep::SLOT_COUNT);
    }
}
