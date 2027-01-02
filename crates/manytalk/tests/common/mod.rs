//! What the harnesses that start `manytalk` share (ADR-032 D.4; slice WS-R1P.4): the command they
//! start it with.

use std::ffi::OsStr;
use std::process::Command;

/// `manytalk` as the tests start it ([`command_at`] of the binary Cargo built).
#[allow(dead_code)]
pub fn manytalk_command() -> Command {
    command_at(env!("CARGO_BIN_EXE_manytalk"))
}

/// The binary at `exe` with `MANYTALK_GC_THREADS` set, unless the environment sets it already, to
/// ADR-032 D.6's fixed count, the processors less one within 1 and 16 — the copy's default before
/// the count-up —, so that the tests' many short runs pay no count-up (D.4: "the test harnesses
/// that start `manytalk` set `MANYTALK_GC_THREADS`"). A test of the count-up removes it.
///
/// Its home — `HOME`, and `USERPROFILE`, which `std::env::home_dir` reads on Windows — is one
/// scratch directory of the build, `manytalk-tests-home` in Cargo's `CARGO_TARGET_TMPDIR` (slice
/// WS-K53), so that nothing a test's command writes under the user's home — the MCP tokens' default
/// files, the token files' holder records (`~/.manytalk/tokens/`) — reaches the real one, and no
/// test's start sweeps it. One directory for every run, which the runs' own sweeps keep empty of
/// what killed servers left, and nothing in the system's temporary directory (the slice review's
/// nit 5); a test that needs a home of its own names one, setting both after.
///
/// The first command makes room for this process's own descriptors, before the test times anything
/// (`mt_platform::make_room_for_descriptors`): a test that opens connections by the clock stood
/// still for seconds at 64, 128 and 256 of them on a busy Linux machine.
#[allow(dead_code)]
pub fn command_at(exe: impl AsRef<OsStr>) -> Command {
    static ROOM: std::sync::Once = std::sync::Once::new();
    ROOM.call_once(mt_platform::make_room_for_descriptors);
    let mut command = Command::new(exe);
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("manytalk-tests-home");
    command.env("HOME", &home).env("USERPROFILE", &home);
    if std::env::var_os("MANYTALK_GC_THREADS").is_none() {
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
        let threads = processors.saturating_sub(1).clamp(1, 16);
        command.env("MANYTALK_GC_THREADS", threads.to_string());
    }
    command
}

/// A directory for what the tests of a file make once and share ([`mt_scratch::shared`]); a test's
/// own is [`mt_scratch::directory`]'s.
#[allow(dead_code)]
pub fn shared(name: &str) -> std::path::PathBuf {
    mt_scratch::shared(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), name)
}

/// Held while a process starts, so that the tests of a binary start one at a time.
///
/// A pipe for one test's process must not pass to another's. macOS has no call that makes such a
/// pipe in one step: the standard library makes it and then marks it, and a process that another
/// test starts in between inherits its end and holds it open as long as it runs. A server then does
/// not see the end of its input when its own test closes it.
static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Starts `command`'s process, one at a time ([`STARTING`]).
#[allow(dead_code)]
pub fn spawned(command: &mut Command) -> std::process::Child {
    let _one = STARTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    command.spawn().expect("the process starts")
}

/// How `command`'s process ended: `Command::status`, started as [`spawned`] does.
#[allow(dead_code)]
pub fn status_of(command: &mut Command) -> std::process::ExitStatus {
    spawned(command).wait().expect("the process is waited for")
}

/// What `command`'s process wrote and how it ended: `Command::output`, started as [`spawned`] does.
#[allow(dead_code)]
pub fn output_of(command: &mut Command) -> std::process::Output {
    use std::process::Stdio;
    let piped = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawned(piped)
        .wait_with_output()
        .expect("the process's output is read")
}

/// The check's kernel image copied to `image`, answering whether it was (slice WS-K85).
///
/// `MT_TEST_KERNEL_IMAGE`, a test-harness variable, names an image `scripts/check.sh` built once
/// from `corpus/` with this checkout's debug binary before any test runs (WS-PF1 counted about 140
/// builds of it per check, every one byte-identical). A helper that would build that image — `build
/// <corpus> -o <image>` and no other option — copies it to `image` instead, the path in its own
/// directory where it built it, so that what a test writes into its image or beside it stays its
/// own and the check's file is only read. Unset or empty, each test builds its image as before;
/// naming no file, it is a test's failure. A test whose subject is the build, or a build of other
/// sources or options, never asks; check.sh names the image to the default build's test binaries
/// alone, so that a feature build's tests (lane F) use the image their own binary builds.
#[allow(dead_code)]
pub fn kernel_from_check(image: &std::path::Path) -> bool {
    let Some(shared) = std::env::var_os("MT_TEST_KERNEL_IMAGE").filter(|v| !v.is_empty()) else {
        return false;
    };
    let shared = std::path::PathBuf::from(shared);
    if let Err(error) = std::fs::copy(&shared, image) {
        panic!(
            "MT_TEST_KERNEL_IMAGE={} cannot be copied to {}: {error}",
            shared.display(),
            image.display()
        );
    }
    true
}

/// The size of the kernel image's file at `image` and `room` MiB more, in MiB: the value of
/// `--heap-fixed` or `--heap-limit` for a test that needs a given room beside the image. A size of
/// its own would leave less from one change of the corpus to the next.
#[allow(dead_code)]
pub fn mib_beside(image: impl AsRef<std::path::Path>, room: u64) -> u64 {
    let bytes = std::fs::metadata(image).expect("the kernel image").len();
    bytes.div_ceil(1 << 20) + room
}

/// `manytalk` as [`manytalk_command`] starts it, under a soft limit of `limit` open descriptors
/// (slice WS-RJ3): on POSIX through `/bin/sh -c 'ulimit -S -n <limit> && exec "$0" "$@"'`, the
/// arguments added after it reaching the binary, which keeps the shell's process; elsewhere —
/// Windows counts no socket against such a limit — the plain command.
#[allow(dead_code)]
pub fn manytalk_with_descriptors(limit: u32) -> Command {
    if cfg!(unix) {
        let mut command = command_at("/bin/sh");
        command.args([
            "-c".to_string(),
            format!("ulimit -S -n {limit} && exec \"$0\" \"$@\""),
            env!("CARGO_BIN_EXE_manytalk").to_string(),
        ]);
        command
    } else {
        manytalk_command()
    }
}

/// Silent connections to a served port (slice WS-RJ3): a thread of its own opens one every
/// `1 / per_second` and keeps it, never writing a byte, until [`Flood::stop`]. A connection the
/// server has closed is let go at once (the review of slice WS-RJ3, M1): the test process holds
/// only those still open, so that it stays within a default limit of 256 descriptors however many
/// the flood opens.
#[allow(dead_code)]
pub struct Flood {
    done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<(usize, usize, usize)>>,
}

/// Whether the server closed `stream`: its end there to read, or a reset; the stream is in
/// non-blocking mode.
#[allow(dead_code)]
fn closed_by_server(stream: &std::net::TcpStream) -> bool {
    use std::io::Read;
    let mut byte = [0u8; 1];
    match (&*stream).read(&mut byte) {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => error.kind() != std::io::ErrorKind::WouldBlock,
    }
}

#[allow(dead_code)]
impl Flood {
    /// Starts the flood on 127.0.0.1:`port`.
    pub fn start(port: u16, per_second: u32) -> Flood {
        use std::sync::atomic::Ordering;
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let thread = {
            let done = std::sync::Arc::clone(&done);
            std::thread::spawn(move || {
                let address = std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, port));
                let pause = std::time::Duration::from_secs(1) / per_second.max(1);
                let mut held: Vec<std::net::TcpStream> = Vec::new();
                let (mut opened, mut closed, mut refused) = (0, 0, 0);
                while !done.load(Ordering::Acquire) {
                    match std::net::TcpStream::connect_timeout(
                        &address,
                        std::time::Duration::from_millis(200),
                    ) {
                        Ok(stream) => {
                            opened += 1;
                            let _ = stream.set_nonblocking(true);
                            held.push(stream);
                        }
                        Err(_) => refused += 1,
                    }
                    let before = held.len();
                    held.retain(|stream| !closed_by_server(stream));
                    closed += before - held.len();
                    std::thread::sleep(pause);
                }
                closed += held
                    .iter()
                    .filter(|stream| closed_by_server(stream))
                    .count();
                (opened, closed, refused)
            })
        };
        Flood {
            done,
            thread: Some(thread),
        }
    }

    /// Stops the flood: answers how many connections it opened, how many of them the server has
    /// closed by now — their end there to read, or a reset —, and how many connects failed.
    pub fn stop(mut self) -> (usize, usize, usize) {
        self.done.store(true, std::sync::atomic::Ordering::Release);
        self.thread.take().unwrap().join().unwrap()
    }
}

impl Drop for Flood {
    fn drop(&mut self) {
        self.done.store(true, std::sync::atomic::Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The CPU time process `pid` has used, in seconds, as `ps -o time=` prints it (`M:SS.hh` on
/// macOS, `[DD-]HH:MM:SS` on Linux); `None` where `ps` does not answer (Windows; slice WS-RJ3).
#[allow(dead_code)]
pub fn cpu_seconds(pid: u32) -> Option<f64> {
    let output = Command::new("ps")
        .args(["-o", "time=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    let (days, clock) = match text.split_once('-') {
        Some((days, clock)) => (days.parse::<f64>().ok()?, clock),
        None => (0.0, text),
    };
    let mut seconds = 0.0;
    for part in clock.split(':') {
        seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(days * 86_400.0 + seconds)
}

/// The variable that names an address of this machine on a network, for the cases that need one.
#[allow(dead_code)]
pub const NETWORK_ADDRESS: &str = "TESSERA_NETWORK_ADDRESS";

/// The address on which `case` runs its processes ([`NETWORK_ADDRESS`]; TM7's slice 7l, the cases
/// M1-04 to M1-08); without one the case says that it was skipped. Such a case opens listeners that
/// the network reaches: whoever sets the variable decides that. A loopback address tries the cases
/// themselves, and shows nothing of a network.
#[allow(dead_code)]
pub fn network_address(case: &str) -> Option<std::net::IpAddr> {
    let Some(address) = std::env::var_os(NETWORK_ADDRESS) else {
        println!("skipped: {case}: {NETWORK_ADDRESS} names no address of this machine");
        return None;
    };
    let address = address.to_string_lossy();
    Some(address.parse().unwrap_or_else(|error| {
        panic!("{NETWORK_ADDRESS}: `{address}` is no literal address: {error}")
    }))
}

/// Process `pid` has room for the descriptors that its limit allows, which is this process's, up to
/// 1,024 (`mt_platform::make_room_for_descriptors`): `FDSize` of its status on Linux. Nowhere else
/// is there such a table to see.
#[allow(dead_code)]
pub fn assert_room_for_descriptors(pid: u32) {
    if !cfg!(target_os = "linux") {
        return;
    }
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).expect("its status");
    let row = status.lines().find_map(|line| line.strip_prefix("FDSize:"));
    let size: u64 = row.expect("a size").trim().parse().expect("a number");
    let allowed = mt_platform::descriptor_limit().map_or(1_024, |limit| limit.min(1_024));
    assert!(size >= allowed, "room for {size} descriptors of {allowed}");
}

/// The processor time that process `pid` has taken so far.
#[cfg(unix)]
#[allow(dead_code)]
pub fn processor_time(pid: u32) -> std::time::Duration {
    if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        // After the name in parentheses: user and system time, in hundredths of a second.
        let fields: Vec<&str> = stat[stat.rfind(')').unwrap() + 2..].split(' ').collect();
        let ticks = |field: usize| fields[field].parse::<u64>().unwrap();
        return std::time::Duration::from_millis((ticks(11) + ticks(12)) * 10);
    }
    let ps = std::process::Command::new("ps")
        .args(["-o", "time=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&ps.stdout).trim().replace(',', ".");
    let seconds = text
        .split(':')
        .fold(0.0, |sum, part| sum * 60.0 + part.parse::<f64>().unwrap());
    std::time::Duration::from_secs_f64(seconds)
}
