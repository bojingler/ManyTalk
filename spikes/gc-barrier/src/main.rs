//! Spike `gc-barrier`: a first reading of what the collector barriers cost (ADR-031 K row 4, slice
//! WS-P8.3; the owner's "I would need a first reading to decide on this", 2026-11-10 14:07). It
//! compiles the barrier forms of ADR-030 J.3 and ADR-030A F.6, I.5 and I.11 and reads real time;
//! it sets no limit and decides nothing. Standard library only.
//!
//! `gc-barrier [--part a|b|all|z|s|zs] [--qos p|e] [--rounds N] [--quick] [--threads K,K,..]
//! [--share-rounds N]`, in release. Parts `z` and `s` are slice WS-Z2's rows for zoning (ADR-033
//! D.3): the tight loop with the generational filter, the records, the card marks and the combined
//! site, the hand-in alone, and the sharing shape at each `K` threads.
//! Output: tab-separated `META`, `A`, `B`, `CORES`, `ZC`, `S`, `SC` lines for `analyse.py` and
//! `analyse_z.py`.

mod clock;
mod fast;
mod slow;
mod zone;

use clock::Qos;

fn main() {
    let (mut part, mut qos, mut rounds, mut quick) = ("all".to_string(), Qos::P, 61usize, false);
    let (mut threads, mut share_rounds): (Vec<usize>, usize) = (vec![1], 21);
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
            "--threads" => {
                let t = it.next().expect("--threads K,K,..");
                threads = t.split(',').map(|x| x.parse().expect("--threads K,K,..")).collect();
            }
            "--share-rounds" => share_rounds = it.next().expect("--share-rounds N").parse().expect("--share-rounds N"),
            other => panic!("unknown argument {other}"),
        }
    }
    if quick {
        rounds = rounds.min(5);
    }
    clock::set_qos(qos);
    let unit = clock::ns_per_unit();
    println!("META\tqos\t{}", if qos == Qos::P { "p" } else { "e" });
    println!("META\tquantum_ns\t{}", clock::quantum_ns(unit));
    println!("META\tns_per_unit\t{unit:.5}");
    println!("META\tarch\t{}", std::env::consts::ARCH);
    println!("META\tos\t{}", std::env::consts::OS);
    println!("META\tlogical_cpus\t{}", std::thread::available_parallelism().map_or(0, |n| n.get()));
    println!("META\trounds\t{rounds}");
    println!("META\tcores_at_start\t{}", clock::cpu_number());
    if part == "a" || part == "all" {
        fast::part_a(rounds, 5, quick, qos);
    }
    if part == "b" || part == "all" {
        slow::part_b(quick, qos);
    }
    if part == "z" || part == "zs" {
        zone::part_z(rounds, 5, quick);
        zone::z_handin(zone::POOL_MAX, if quick { 5_000 } else { 100_000 });
    }
    if part == "s" || part == "zs" {
        let n = if quick { 1 << 15 } else { 1 << 18 };
        for &k in &threads {
            zone::part_share(k, if quick { share_rounds.min(5) } else { share_rounds }, 3, n, qos);
        }
    }
}
