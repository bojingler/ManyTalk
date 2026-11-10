//! Spike `gc-barrier`: a first reading of what the collector barriers cost (ADR-031 K row 4, slice
//! WS-P8.3; the owner's "I would need a first reading to decide on this", 2026-11-10 14:07). It
//! compiles the barrier forms of ADR-030 J.3 and ADR-030A F.6, I.5 and I.11 and reads real time;
//! it sets no limit and decides nothing. Standard library only.
//!
//! `gc-barrier [--part a|b|all] [--qos p|e] [--rounds N] [--quick]`, in release.
//! Output: tab-separated `META`, `A`, `B`, `CORES` lines, one per reading, for `analyse.py`.

mod clock;
mod fast;
mod slow;

use clock::Qos;

fn main() {
    let (mut part, mut qos, mut rounds, mut quick) = ("all".to_string(), Qos::P, 61usize, false);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--part" => part = it.next().expect("--part a|b|all").clone(),
            "--qos" => {
                qos = match it.next().expect("--qos p|e").as_str() {
                    "p" => Qos::P,
                    "e" => Qos::E,
                    other => panic!("--qos {other}"),
                }
            }
            "--rounds" => rounds = it.next().expect("--rounds N").parse().expect("--rounds N"),
            "--quick" => quick = true,
            other => panic!("unknown argument {other}"),
        }
    }
    if quick {
        rounds = rounds.min(5);
    }
    clock::set_qos(qos);
    println!("META\tqos\t{}", if qos == Qos::P { "p" } else { "e" });
    println!("META\tquantum_ns\t{}", clock::QUANTUM_NS);
    println!("META\tns_per_unit\t{:.5}", clock::ns_per_unit());
    println!("META\trounds\t{rounds}");
    println!("META\tcores_at_start\t{}", clock::cpu_number());
    if part == "a" || part == "all" {
        fast::part_a(rounds, 5, quick, qos);
    }
    if part == "b" || part == "all" {
        slow::part_b(quick, qos);
    }
}
