//! One wait for the first of many sockets (ADR-T01 F row H7; ADR-007's
//! amendment of slice tessera-carrier): which of up to a thousand connections and listeners can be
//! read from, or take bytes, without a thread for each.
//!
//! `std` waits on one socket at a time, under its own read or send timeout. A [`SocketSet`] asks
//! the system about all of its sockets in one call:
//!
//! - **macOS, Linux and the other Unixes:** `poll` from the C library, declared by hand. It takes a
//!   table of descriptors, which it does not keep, so nothing is registered and nothing has to be
//!   taken back; its cost grows with the table, which `mt-net` bounds. `kqueue` and `epoll` would
//!   spare that cost, and be two mechanisms with a state of their own each.
//! - **Windows:** `WSAPoll`, which the crate has called since D52, over the same table.
//!
//! A set borrows its sockets, so none is closed while it is asked about.

use std::io;
use std::marker::PhantomData;
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

/// Sockets and what is asked about each, in the order they were added.
#[derive(Default)]
pub struct SocketSet<'a> {
    entries: Vec<imp::PollFd>,
    sockets: PhantomData<&'a TcpStream>,
}

impl<'a> SocketSet<'a> {
    /// A set of no socket.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `stream` and answers its place in the set: whether it can be read from (`read`) — bytes
    /// have arrived, or its end, or an error — and whether it takes bytes (`write`). An error or
    /// the peer's hanging up is reported whatever is asked.
    pub fn add_stream(&mut self, stream: &'a TcpStream, read: bool, write: bool) -> usize {
        self.entries.push(imp::entry(stream, read, write));
        self.entries.len() - 1
    }

    /// Adds `listener` and answers its place in the set: whether a connection waits in its backlog.
    pub fn add_listener(&mut self, listener: &'a TcpListener) -> usize {
        self.entries.push(imp::entry(listener, true, false));
        self.entries.len() - 1
    }

    /// Whether the set has no socket.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Waits at most `timeout`, rounded up to whole milliseconds, until something asked about is so
    /// of one socket, and answers of how many it is ([`is_ready`](Self::is_ready) says which): 0
    /// when the time passed, or when a signal ended the wait early. A zero `timeout` only looks. A
    /// set of no socket waits for the time.
    pub fn wait(&mut self, timeout: Duration) -> io::Result<usize> {
        if self.entries.is_empty() {
            std::thread::sleep(timeout);
            return Ok(0);
        }
        let millis = i32::try_from(timeout.as_nanos().div_ceil(1_000_000)).unwrap_or(i32::MAX);
        match imp::poll_all(&mut self.entries, millis) {
            // What the entries hold after a failed call is not specified.
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                for entry in &mut self.entries {
                    entry.revents = 0;
                }
                Ok(0)
            }
            answer => answer,
        }
    }

    /// Whether the last [`wait`](Self::wait) found something asked about, or an error, of the
    /// socket at `place`.
    pub fn is_ready(&self, place: usize) -> bool {
        self.entries
            .get(place)
            .is_some_and(|entry| entry.revents != 0)
    }
}

#[cfg(unix)]
mod imp {
    use std::ffi::{c_int, c_short};
    use std::io;
    use std::os::fd::{AsFd, AsRawFd};

    /// `struct pollfd { int fd; short events; short revents; }`, the same on every Unix.
    #[repr(C)]
    pub(super) struct PollFd {
        fd: c_int,
        events: c_short,
        pub(super) revents: c_short,
    }

    /// Data other than high-priority data may be read without blocking (1 on every Unix).
    const POLLIN: c_short = 0x0001;
    /// Normal data may be written without blocking (4 on every Unix).
    const POLLOUT: c_short = 0x0004;
    /// An error, or a pipe that nobody reads (8 on every Unix). Reported whatever was asked about.
    pub(super) const POLLERR: c_short = 0x0008;
    /// The other end was closed (16 on every Unix). Reported likewise, but on macOS only to one who asks
    /// about something.
    pub(super) const POLLHUP: c_short = 0x0010;

    /// `nfds_t`: `unsigned long` in Linux's C libraries, `unsigned int` on macOS and the BSDs.
    #[cfg(target_os = "linux")]
    type Count = std::ffi::c_ulong;
    #[cfg(not(target_os = "linux"))]
    type Count = std::ffi::c_uint;

    unsafe extern "C" {
        /// `int poll(struct pollfd fds[], nfds_t nfds, int timeout)`: how many entries have
        /// `revents` set, 0 when `timeout` milliseconds passed, or -1 with `errno` set.
        fn poll(fds: *mut PollFd, nfds: Count, timeout: c_int) -> c_int;
    }

    pub(super) fn entry(socket: &impl AsFd, read: bool, write: bool) -> PollFd {
        PollFd {
            fd: socket.as_fd().as_raw_fd(),
            events: if read { POLLIN } else { 0 } | if write { POLLOUT } else { 0 },
            revents: 0,
        }
    }

    pub(super) fn poll_all(entries: &mut [PollFd], millis: c_int) -> io::Result<usize> {
        let count = Count::try_from(entries.len())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: the pointer and the count describe `entries`, a live slice of `pollfd`s this call
        // borrows exclusively; `poll` reads each and writes its `revents` alone, and keeps no
        // pointer after it returns. A descriptor that were closed would be reported (`POLLNVAL`),
        // and none is: the set borrows its sockets.
        let ready = unsafe { poll(entries.as_mut_ptr(), count, millis) };
        usize::try_from(ready).map_err(|_| io::Error::last_os_error())
    }
}

/// Whether nobody can read any more what is written to `output`, a pipe or a socket whose other end was
/// closed: `poll`, asked about writing, which neither writes nor waits. Not for a file, and not for an end
/// that only writes no more. On Windows nothing answers that for a pipe but a write.
#[cfg(unix)]
pub fn reader_gone(output: &impl std::os::fd::AsFd) -> bool {
    let mut entries = [imp::entry(output, false, true)];
    imp::poll_all(&mut entries, 0).is_ok()
        && entries[0].revents & (imp::POLLERR | imp::POLLHUP) != 0
}

#[cfg(all(test, unix))]
mod reader_gone_tests {
    use super::reader_gone;
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    #[test]
    fn a_reader_that_went_away_is_seen_without_a_write() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        assert!(!reader_gone(&writer));
        writer.write_all(b"unread").unwrap();
        assert!(!reader_gone(&writer));
        drop(reader);
        assert!(reader_gone(&writer));

        let (ours, theirs) = UnixStream::pair().unwrap();
        theirs.shutdown(std::net::Shutdown::Write).unwrap();
        assert!(!reader_gone(&ours), "it reads still");
        drop(theirs);
        assert!(reader_gone(&ours));

        let file = mt_scratch_file();
        assert!(!reader_gone(&file));
    }

    fn mt_scratch_file() -> std::fs::File {
        std::fs::File::open(std::env::current_exe().unwrap()).unwrap()
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::io::{AsRawSocket, AsSocket};

    use crate::windows::{POLLRDNORM, POLLWRNORM};
    pub(super) use crate::windows::{PollFd, poll_sockets as poll_all};

    pub(super) fn entry(socket: &impl AsSocket, read: bool, write: bool) -> PollFd {
        PollFd {
            fd: socket.as_socket().as_raw_socket() as usize,
            events: if read { POLLRDNORM } else { 0 } | if write { POLLWRNORM } else { 0 },
            revents: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::Ipv4Addr;
    use std::time::Instant;

    const PATIENT: Duration = Duration::from_secs(5);

    fn pair(listener: &TcpListener) -> (TcpStream, TcpStream) {
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let far = listener.accept().unwrap().0;
        (near, far)
    }

    #[test]
    fn the_first_of_many_sockets_ends_the_wait_and_is_named() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut pairs: Vec<_> = (0..20).map(|_| pair(&listener)).collect();
        let ready_of = |pairs: &[(TcpStream, TcpStream)], timeout| {
            let mut set = SocketSet::new();
            let first = set.add_listener(&listener);
            let places: Vec<_> = pairs
                .iter()
                .map(|(near, _)| set.add_stream(near, true, false))
                .collect();
            let count = set.wait(timeout).unwrap();
            let ready: Vec<_> = places
                .iter()
                .enumerate()
                .filter(|(_, place)| set.is_ready(**place))
                .map(|(index, _)| index)
                .collect();
            assert_eq!(count, ready.len() + usize::from(set.is_ready(first)));
            (set.is_ready(first), ready)
        };
        // Nothing has arrived: the wait takes its time.
        let started = Instant::now();
        assert_eq!(ready_of(&pairs, Duration::from_millis(30)), (false, vec![]));
        assert!(started.elapsed() >= Duration::from_millis(25));
        assert_eq!(ready_of(&pairs, Duration::ZERO), (false, vec![]));
        // Bytes for one, the end of another, and a connection in the backlog.
        pairs[7].1.write_all(b"x").unwrap();
        assert_eq!(ready_of(&pairs, PATIENT), (false, vec![7]));
        pairs[12].1.shutdown(std::net::Shutdown::Write).unwrap();
        let started = Instant::now();
        while ready_of(&pairs, PATIENT) != (false, vec![7, 12]) {
            assert!(started.elapsed() < PATIENT, "the end was never reported");
        }
        let _waiting = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        while ready_of(&pairs, PATIENT) != (true, vec![7, 12]) {
            assert!(
                started.elapsed() < PATIENT,
                "the backlog was never reported"
            );
        }
    }

    #[test]
    fn a_socket_takes_bytes_until_its_buffers_are_full() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let (near, _far) = pair(&listener);
        let takes = |timeout| {
            let mut set = SocketSet::new();
            let place = set.add_stream(&near, false, true);
            set.wait(timeout).unwrap() == 1 && set.is_ready(place)
        };
        assert!(takes(PATIENT));
        // Windows' loopback buffers 128 MiB and more before a send blocks (ADR-024 B.12).
        if cfg!(windows) {
            return;
        }
        near.set_nonblocking(true).unwrap();
        // Full once the other end's buffer is too, which takes from this one's meanwhile.
        let block = [0u8; 1 << 16];
        let mut sent = 0;
        while takes(Duration::from_millis(50)) {
            while let Ok(count) = (&near).write(&block) {
                sent += count;
                assert!(sent < 1 << 28, "a send never blocked");
            }
        }
    }

    #[test]
    fn a_set_of_no_socket_waits_for_the_time() {
        let started = Instant::now();
        let mut set = SocketSet::new();
        assert!(set.is_empty());
        assert_eq!(set.wait(Duration::from_millis(20)).unwrap(), 0);
        assert!(started.elapsed() >= Duration::from_millis(20));
        assert!(!set.is_ready(0));
    }
}
