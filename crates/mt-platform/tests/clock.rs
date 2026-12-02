//! The clock that keeps counting while the machine sleeps (ADR-T01 F row H13, on the branch
//! TESSERA; its decisions T43 and T46): `continuous_micros` advances, never goes back, keeps
//! `Instant`'s pace while the machine is awake, and counts from the machine's boot rather than
//! from the process's first reading — a second process reads between two readings of the first,
//! and on macOS and Linux the reading is the system's own uptime (`kern.boottime`,
//! `/proc/uptime`). That it counts the time suspended no test can show, since none may suspend
//! the machine: ADR-T01's notes of slice tessera-hood-clock give the manual check.

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use mt_platform::continuous_micros;

/// How far two readings may stray from the truth by the clock's own resolution: Windows'
/// interrupt time moves at each clock tick, at most 15.625 ms; macOS's reading is whole
/// microseconds and Linux's nanoseconds, so a millisecond covers them.
const TICK: Duration = if cfg!(windows) {
    Duration::from_millis(16)
} else {
    Duration::from_millis(1)
};

fn now() -> u64 {
    continuous_micros().expect("the platform has a clock that counts through sleep")
}

#[test]
fn it_advances_and_never_goes_back() {
    let first = now();
    assert!(
        first > 0,
        "a machine has been up for some time at its first reading"
    );
    let mut last = first;
    for _ in 0..100_000 {
        let reading = now();
        assert!(
            reading >= last,
            "the clock went back from {last} to {reading}"
        );
        last = reading;
    }
    thread::sleep(Duration::from_millis(40));
    let later = now();
    let floor = (Duration::from_millis(40) - TICK).as_micros() as u64;
    assert!(
        later - first >= floor,
        "40 ms of sleep advanced the clock by {} µs",
        later - first
    );
}

#[test]
fn it_keeps_instants_pace_while_the_machine_is_awake() {
    // Each reading is bracketed by two of `Instant`'s, so that a preemption between them widens
    // the bounds and never fails the test.
    let before_first = Instant::now();
    let first = now();
    let after_first = Instant::now();
    thread::sleep(Duration::from_millis(200));
    let before_second = Instant::now();
    let second = now();
    let after_second = Instant::now();
    let elapsed = Duration::from_micros(second - first);
    let shortest = before_second - after_first;
    let longest = after_second - before_first;
    // The time service slews macOS's and Linux's clocks by at most 500 ppm; a tenth of a
    // percent and a tick are room enough.
    let slack = TICK + longest / 1_000;
    assert!(
        elapsed + slack >= shortest && elapsed <= longest + slack,
        "the clock advanced {elapsed:?} while Instant advanced between {shortest:?} and \
         {longest:?}"
    );
}

/// The variable that tells this binary, started again by
/// [`another_process_reads_the_same_clock`], to print its reading and nothing else.
const CHILD: &str = "MT_PLATFORM_CLOCK_CHILD";

#[test]
fn another_process_reads_the_same_clock() {
    const NAME: &str = "another_process_reads_the_same_clock";
    if std::env::var_os(CHILD).is_some() {
        println!("reading={}", now());
        return;
    }
    let before = now();
    let out = Command::new(std::env::current_exe().expect("this test binary"))
        .args([NAME, "--exact", "--nocapture", "--test-threads", "1"])
        .env(CHILD, "1")
        .output()
        .expect("the second process starts");
    let after = now();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the second process: {}\n{text}",
        out.status
    );
    let reading: u64 = text
        .lines()
        // The harness may print the test's name on the same line first.
        .find_map(|line| line.split_once("reading=").map(|(_, value)| value))
        .and_then(|value| value.split_whitespace().next()?.parse().ok())
        .unwrap_or_else(|| panic!("no reading in the second process's output:\n{text}"));
    // A clock of the process's own would read near zero in the second process.
    assert!(
        before <= reading && reading <= after,
        "the second process read {reading}, outside {before}..={after}"
    );
}

/// The machine's uptime by another way than the clock's: the wall clock less `kern.boottime`
/// (`sysctl -n`, `{ sec = …, usec = … } …`) on macOS, the first field of `/proc/uptime` on Linux.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn uptime() -> Duration {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("/usr/sbin/sysctl")
            .args(["-n", "kern.boottime"])
            .output()
            .expect("sysctl runs");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let field = |name: &str| -> u64 {
            let start = text.find(name).expect("the field is printed") + name.len();
            text[start..]
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|digits| digits.parse().ok())
                .expect("the field is a number")
        };
        let boot = Duration::from_secs(field("sec = ")) + Duration::from_micros(field("usec = "));
        let wall = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the wall clock is after 1970");
        wall - boot
    }
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/uptime").expect("/proc/uptime is readable");
        let seconds: f64 = text
            .split_whitespace()
            .next()
            .and_then(|field| field.parse().ok())
            .expect("the first field is the uptime in seconds");
        Duration::from_secs_f64(seconds)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn its_zero_point_is_the_machines_boot() {
    let reading = Duration::from_micros(now());
    let uptime = uptime();
    let apart = reading.abs_diff(uptime);
    assert!(
        apart < Duration::from_secs(2),
        "the clock reads {reading:?} and the uptime is {uptime:?}"
    );
}
