//! The clock, the calling thread's core number and its quality of service (ADR-031 K row 4; slice
//! WS-P8.3 part C). On arm64 the clock is the generic counter `cntvct_el0` read directly (the
//! register `mach_absolute_time` reads): a new value every 41.67 ns on the release machine (24 MHz),
//! which is the resolution of every single reading. Elsewhere it falls back to `Instant` in
//! nanoseconds (the x86-64 rows are a later step).

/// The counter's quantum on the release machine: 24 MHz, so 41.67 ns between distinct readings
/// whatever the unit of the value read (`calibrate`). On this macOS the counter's *value* steps
/// by about 41.67 per tick: a difference of readings is close to nanoseconds, in steps of the
/// quantum; the binary calibrates and reports the unit (`META ns_per_unit`).
pub const QUANTUM_NS: f64 = 1e9 / 24e6;

/// Calibrates the counter's unit against `Instant` over about 100 ms: nanoseconds per unit.
pub fn ns_per_unit() -> f64 {
    let (t0, i0) = (ticks(), std::time::Instant::now());
    while i0.elapsed().as_millis() < 100 {}
    let (t1, ns) = (ticks(), i0.elapsed().as_nanos() as f64);
    ns / (t1 - t0) as f64
}

/// The counter, serialised with `isb` so that a reading is not moved across the code it brackets.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub fn ticks() -> u64 {
    let t: u64;
    // SAFETY: reads a register the operating system exposes to user code.
    unsafe { core::arch::asm!("isb", "mrs {t}, cntvct_el0", t = out(reg) t, options(nostack, preserves_flags)) };
    t
}

#[cfg(not(target_arch = "aarch64"))]
pub fn ticks() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

/// The two classes the slice runs under: `P` (user-interactive) and `E` (background, which macOS
/// keeps on the efficiency cores; a macOS process cannot pin a thread to a core).
#[derive(Clone, Copy, PartialEq)]
pub enum Qos {
    P,
    E,
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn pthread_set_qos_class_self_np(qos: u32, relative: i32) -> i32;
    fn pthread_cpu_number_np(cpu: *mut usize) -> i32;
}

/// `QOS_CLASS_USER_INTERACTIVE` and `QOS_CLASS_BACKGROUND` of `<sys/qos.h>`.
#[cfg(target_os = "macos")]
const QOS_USER_INTERACTIVE: u32 = 0x21;
#[cfg(target_os = "macos")]
const QOS_BACKGROUND: u32 = 0x09;

pub fn set_qos(q: Qos) {
    #[cfg(target_os = "macos")]
    // SAFETY: both are documented libSystem calls on the calling thread.
    unsafe {
        let class = if q == Qos::P { QOS_USER_INTERACTIVE } else { QOS_BACKGROUND };
        assert_eq!(pthread_set_qos_class_self_np(class, 0), 0, "pthread_set_qos_class_self_np");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = q;
}

/// The core this thread runs on now, `usize::MAX` when the platform does not say.
pub fn cpu_number() -> usize {
    #[cfg(target_os = "macos")]
    // SAFETY: `pthread_cpu_number_np` writes one `size_t` (macOS 11+).
    unsafe {
        let mut c = usize::MAX;
        if pthread_cpu_number_np(&mut c) == 0 { c } else { usize::MAX }
    }
    #[cfg(not(target_os = "macos"))]
    usize::MAX
}

/// Counts of the cores seen, printed sorted as `core:count` pairs.
#[derive(Default, Clone)]
pub struct Cores(pub std::collections::BTreeMap<usize, u64>);

impl Cores {
    pub fn note(&mut self, c: usize) {
        *self.0.entry(c).or_insert(0) += 1;
    }
    pub fn text(&self) -> String {
        let v: Vec<String> = self.0.iter().map(|(c, n)| format!("{c}:{n}")).collect();
        v.join(",")
    }
}
