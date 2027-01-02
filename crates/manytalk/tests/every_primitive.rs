//! §28.2: no primitive changes a protected runtime object that it isn't meant for, or makes a second one.
//!
//! Any method may name any primitive. So each primitive of the registry becomes a method of `Object` here and is
//! sent to each kind of protected object, and with each as an argument to ordinary receivers. What reflection
//! shows of the protected object has to be as before, and the answer is no other object of its class, and never an
//! activation's environment (§28.1). Of the value classes
//! whose instances the runtime alone completes the answer is a good one or none. The list is the registry's: a
//! primitive that is added later is asked without anybody thinking of it.

mod common;

use std::path::PathBuf;
use std::sync::Mutex;

use mt_interp::primitives::PrimitiveRegistry;

/// Those that answer another object of the receiver's class and are meant to. The first four make one: that is its
/// creation (§28.2), which a program can have at any time. The others answer one that there is, a class or the
/// context of another activation of the process, or a reference with fewer rights.
const MEANT_TO: [&str; 8] = [
    "regionCreate",
    "sharedRegionCreate",
    "sharedStorageCreate",
    "transferReceiverCreate",
    "behaviorSuperclass",
    "contextHome",
    "objectClassOf",
    "sharedReadOnly",
];

/// How many primitives one run tries.
const AT_ONCE: usize = 12;

const SOURCE: &str = include_str!("data/EveryPrimitive.class.st");

#[test]
fn no_primitive_changes_or_doubles_a_protected_object() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return;
    }
    let dir = common::shared("every-primitive");
    let package = dir.join("src/Every-Primitive");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(package.join("EveryPrimitive.class.st"), SOURCE).unwrap();
    std::fs::write(
        package.join("package.st"),
        "Package { #name : #'Every-Primitive', #requires : [ #'Kernel-Actors' ] }\n",
    )
    .unwrap();
    let image = dir.join("every.mtimage");
    let built = common::manytalk_command()
        .arg("build")
        .args([&corpus, &dir.join("src")])
        .arg("-o")
        .arg(&image)
        .env_remove("MANYTALK_GC_STRESS")
        .output()
        .expect("the manytalk binary runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let registry = PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]);
    let all: Vec<(&str, u8)> = (registry.names())
        .map(|name| (name, registry.arguments(name.as_bytes())))
        .collect();
    let batches = Mutex::new(all.chunks(AT_ONCE).enumerate());
    let found = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 8));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let Some((number, batch)) = batches.lock().unwrap().next() else {
                        return;
                    };
                    let work = dir.join(format!("run-{number}"));
                    std::fs::create_dir_all(&work).unwrap();
                    let names = (batch.iter())
                        .map(|(name, count)| {
                            format!("{{ #{name}. {count}. {} }}", MEANT_TO.contains(name))
                        })
                        .collect::<Vec<_>>()
                        .join(". ");
                    let out = common::manytalk_command()
                        .current_dir(&work)
                        .args(["run", "--workers", "2", "--image"])
                        .arg(&image)
                        .args(["--eval", &format!("EveryPrimitive tryAll: {{ {names} }}")])
                        .stdin(std::process::Stdio::null())
                        .output()
                        .expect("the manytalk binary runs");
                    let text = String::from_utf8_lossy(&out.stdout);
                    let last = text.lines().last().unwrap_or_default();
                    if last != "#()" {
                        let errors = String::from_utf8_lossy(&out.stderr);
                        found.lock().unwrap().push(format!(
                            "{batch:?}: {} {last} {}",
                            out.status,
                            errors.lines().take(4).collect::<Vec<_>>().join(" / ")
                        ));
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    assert!(found.is_empty(), "{}", found.join("\n"));
}
