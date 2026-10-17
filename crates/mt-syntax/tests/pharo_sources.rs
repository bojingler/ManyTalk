//! Acceptance test (M0 exit criterion, ADR-004): every method in the local Pharo 12
//! `.sources` file must parse. Set `MANYTALK_PHARO_SOURCES` to the file's path; without it
//! the test prints "skipped" and passes.

use std::time::Instant;

use mt_syntax::chunk::{Chunk, ChunkReader};
use mt_syntax::parse_method;

#[test]
fn every_pharo_method_parses() {
    let Ok(path) = std::env::var("MANYTALK_PHARO_SOURCES") else {
        println!("skipped: MANYTALK_PHARO_SOURCES is not set");
        return;
    };
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let started = Instant::now();
    let (mut methods, mut comments, mut others, mut statements) = (0usize, 0usize, 0usize, 0usize);
    let mut failures: Vec<String> = Vec::new();
    for chunk in ChunkReader::new(&bytes) {
        match chunk {
            Chunk::Method {
                class_name,
                is_meta,
                source,
                ..
            } => {
                methods += 1;
                match parse_method(&source) {
                    Ok(node) => statements += node.statements.len(),
                    Err(error) => {
                        let class = if is_meta {
                            format!("{class_name} class")
                        } else {
                            class_name
                        };
                        let first_line = source.lines().next().unwrap_or("").trim();
                        let excerpt = error.span.slice(&source);
                        failures.push(format!(
                            "{class}>>{first_line}\n    {}\n    span {:?} = {:?}",
                            error.describe(&source),
                            error.span,
                            excerpt
                        ));
                    }
                }
            }
            Chunk::ClassComment { .. } => comments += 1,
            Chunk::Other { .. } => others += 1,
        }
    }
    let elapsed = started.elapsed();
    println!(
        "{path}: {} bytes, {methods} methods ({statements} statements), {comments} class comments, {others} other chunks in {elapsed:.2?}; {} failures",
        bytes.len(),
        failures.len()
    );
    for failure in failures.iter().take(50) {
        println!("{failure}\n");
    }
    assert!(methods > 100_000, "unexpectedly few methods: {methods}");
    assert!(
        failures.is_empty(),
        "{} of {methods} methods failed to parse",
        failures.len()
    );
}
