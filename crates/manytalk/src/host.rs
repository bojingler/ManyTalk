//! The CLI's `mt_interp::Host`: the transcript goes to standard output (and a buffer),
//! unhandled-exception reports to standard error — under `manytalk serve` to the `Transcript`
//! service instead ([`HostSettings::report_to_transcript`], ADR-021 D.5) —, `compilerEvaluate`
//! compiles through `mt_boot::live` into the running image, and the `Web-*` host primitives run
//! on a lazily created `mt_net` service pool.
//!
//! # Host primitive mapping
//!
//! `net_operation` (the synchronous externals) receives the primitive's name and `args[0]` =
//! receiver, `args[1..]` = arguments (`corpus/Web-Server/PRIMITIVES.md`); `submit` takes the
//! same arguments for the blocking-service operations and answers the operation id, whose
//! `completion` is converted to the same answer (ADR-011 B.3):
//!
//! | Name | Arguments | `mt_net` operation | Answer |
//! |---|---|---|---|
//! | `netListen` | port, or address (String, without brackets) and port | `listen` on `127.0.0.1:port`, or on the address, which beyond loopback must be granted (T70) | listener handle (SmallInteger) |
//! | `netLocalPort` | listener, or nil for all of them | `local_port`, or `ServicePool::listeners` | SmallInteger, or a ByteArray: of each open listener the port in 2 bytes and when it was bound, in milliseconds of the wall clock, in 8 |
//! | `netAccept` (submitted) | listener, ms or nil | `Operation::Accept` | connection handle, or `nil` on timeout |
//! | `netConnect` (submitted) | port (1–65535), or address (String, without brackets) and port; ms or nil (the operating system's own limit) | `Operation::Connect` to `127.0.0.1:port` or to the address (ADR-T01 F row H4), when it is granted ([`connectable`], T32, T70) | connection handle, or `nil` when refused or not made in time |
//! | `netConnectBegin` (submitted) | as `netConnect` | `Operation::Begin` (H4's amendment), under the same grant | connection handle at once; `netReady` says when it is made or has failed |
//! | `netRead` (submitted) | connection, max, ms or nil | `Operation::Read` | `ByteArray` (empty at end of file), or `nil` on timeout |
//! | `netWrite` (submitted) | connection, bytes (ByteArray or String), ms or nil | `Operation::Write` | SmallInteger count sent |
//! | `netShutdown` | connection | `shutdown` | `nil` |
//! | `netClose` | handle | `close` | `nil` |
//! | `netSecure` (submitted) | connection, role (`#initiator`, `#responder`) | `Operation::Secure` over `mt-trust`'s TLS 1.3 (ADR-T01 F row H8) | `nil` |
//! | `netCarrier` (submitted) | connection | `Operation::Carrier` | `nil` while the handshake runs, 1 once it is over, 0 for a connection without a carrier, 2 for one that was begun and not made |
//! | `netExporter` (submitted) | connection, context (48 bytes) | `Operation::Exporter` | `ByteArray` of 48 bytes |
//! | `netRekey` (submitted) | connection | `Operation::Rekey` | `nil` |
//! | `netReady` (submitted) | Array of handles (at most 1,200), ms or nil | `Operation::Ready` (ADR-T01 F row H7) | `ByteArray`: two bytes, the higher first, for the place from 0 of each handle that is ready; empty when the time passed |
//! | `netPending` (submitted) | listener, places, ms | `Operation::Pending` (ADR-T01 F row H7) | `nil` |
//! | `netOpened` (submitted) | connection | `Operation::Opened` | `nil` |
//! | `netDescriptorLimit` | — | the process's soft limit on open descriptors (ADR-T01 F row H18; `mt_platform::descriptor_limit`), kept once it was read | SmallInteger, or `nil` where there is none or it cannot be read |
//! | `clockMonotonicMillis`, `clockWallMillis` | — | `monotonic_millis` / `wall_millis` | SmallInteger |
//! | `clockContinuousMicros` | — | `continuous_micros`: microseconds since the machine's boot on a clock that counts through sleep (ADR-T01 F row H13; `mt_platform::continuous_micros`) | SmallInteger |
//! | `clockSleepMillis` | ms | the scheduler's clock (`mt-interp`; virtual under `test`, monotonic under `run`, `serve`, `--parallel`), not the host | `nil` |
//! | `entropyBytes` | count | `entropy(count)` | `ByteArray` |
//! | `fileRead` (submitted) | path (String) | `Operation::ReadFile` | `ByteArray` |
//! | `fileWrite` (submitted) | path (String), contents (String or ByteArray) | `Operation::WriteFile` | SmallInteger count written |
//! | `dataAppend` (submitted) | path (String), bytes (ByteArray or String), sync (0 or 1) | `Operation::Data`, `DataKind::Append`, under the data directory granted ([`HostSettings::data_root`], ADR-T01 F row H5) | SmallInteger, the file's size after it |
//! | `dataRead` (submitted) | path, offset (SmallInteger ≥ 0), count (0 to 16 MiB) | `DataKind::Read` | `ByteArray` of at most count bytes |
//! | `dataSize` (submitted) | path | `DataKind::Size` | SmallInteger, or `nil` when the file does not exist |
//! | `dataList` (submitted) | path (`''` the data directory itself) | `DataKind::List` | `ByteArray`: a line per entry, sorted bytewise, a directory's name ending in `/` |
//! | `dataDelete` (submitted) | path | `DataKind::Delete` | SmallInteger 1 when a file was removed, 0 when none was there |
//! | `dataReplace` (submitted) | path, bytes | `DataKind::Replace` | SmallInteger, the bytes written |
//! | `dataTruncate` (submitted) | path, size (SmallInteger ≥ 0) | `DataKind::Truncate` | SmallInteger, the new size |
//! | `trustKeyGenerate` to `trustSecretDerive` (submitted, nine) | [`crate::trust`]'s table | `Operation::Hosted` over `mt-trust`, under the directories granted ([`HostSettings::trust`], ADR-T01 F row H8) | [`crate::trust`]'s table |
//! | `fileAppend` | the journal's path (String), one line (String or ByteArray), sync (0 or 1) | [`crate::journal::Journal::append`] (`manytalk mcp --project`, `serve --project --mcp`) | SmallInteger, the journal's size |
//! | `sourcesSnapshot` | unit (SmallInteger) | [`crate::journal::Journal::snapshot`] | `ByteArray` of JSON |
//! | `sourcesCompare` | none, or the number of a poll's walk, or `nil` | [`crate::journal::Journal::compare`] | `ByteArray` of JSON |
//! | `sourcesWritten` | path relative to the sources root (String) | [`crate::journal::Journal::written`] | `ByteArray` of the hash, or `nil` |
//! | `journalRecovery` | — | [`crate::journal::Journal::recovery`] | `ByteArray` of JSON, or `nil` without a journal |
//! | `journalEntry` | seq (SmallInteger) | [`crate::journal::Journal::entry`] | `ByteArray` of JSON, or `nil` |
//! | `sourcesDiverged` | `nil`, or an Array of paths relative to the sources root; texts (0 or 1) | [`crate::sources::Sources::diverged`] (every sources root; ADR-035 K.8; since slice WS-MV10 with `takingOver`, K.7's take-over) | `ByteArray` of JSON |
//! | `sourcesRebase` | path relative to the sources root (String), hash (String, or `absent`), journal (0 or 1) | [`crate::sources::Sources::rebase`], and with journal 1 — a file taken in, not one the poll found the image's — the journal's expectation ([`crate::journal::Journal::rebase`]) | SmallInteger 1 when taken in, 0 when the file changed again |
//! | `stdioReadLine` | — | the line channel's input ([`crate::channel::Inbox::take`]; `manytalk mcp` alone) | `ByteArray` of the next line, `nil` when none waits, a SmallInteger for a line too long that was dropped (its length), an empty `ByteArray` at the end of the input |
//! | `stdioWriteLine` | message (String or ByteArray, no line end) | the line channel's output ([`crate::channel::Outbox::write_line`]; `manytalk mcp` alone); a SmallInteger is no message but how many of the lines it took the image has not done yet ([`crate::channel::Inbox::owes`]) | `nil`; for a SmallInteger how much of it the image may still do, 0 all, 1 what writes but no evaluation, 2 nothing |
//!
//! The pool's completion waker is the scheduler's `service_completed`, so a parked process
//! wakes as soon as its completion is queued; the re-executed primitive then takes it. Only the
//! operations `submit` submits reach it. Those of `net_operation` — the synchronous externals,
//! and the suspending primitives of a process outside the scheduler — run through `SyncNet`,
//! whose calling worker collects each completion itself: they bypass the waker, since no
//! registration would ever claim their ids among the scheduler's early completions (ADR-011
//! notes "WS-K6"; §27.1).
//!
//! A `NetError` becomes `HostError::Io` (the primitive fails and the corpus signals
//! `NetError`); a wrong argument type `HostError::Unsupported`; an unknown name
//! `HostError::Unsupported`.
//!
//! `netConnect` and `netConnectBegin` reach only what they are granted (TESSERA's
//! decisions T32 and T70; [`connectable`]): on loopback a port one of the image's own open listeners
//! is bound to; and every address and port `manytalk run --connect` names, a bare port `127.0.0.1`'s
//! ([`NetPool::grant`]). Any other fails the primitive before an attempt, with
//! [`CONNECT_NOT_GRANTED`]. `netListen` binds loopback without a grant, and beyond it what `manytalk
//! run --listen` names. Every other command grants none of either. What goes beyond loopback carries
//! no plain byte, which the pool sees to (`mt_net`).
//!
//! `fileRead` and `fileWrite` are the image's only ways to the file system and are off unless a
//! command grants them: `manytalk serve --assets-dir <dir>` sets [`HostSettings::file_root`], and
//! the host then reads files inside that directory (the path is resolved and must stay under the
//! canonical root, so `..` does not escape); `manytalk serve --sources-dir <dir>` sets
//! [`HostSettings::sources_root`] (ADR-021 D.6, slice WS-E8.4), and the host then writes — and
//! reads back — exactly the Tonel files of that directory's package directories,
//! `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st` and `<Package>/package.st`,
//! under `mt_net::sources`' rules (canonical paths inside the root, no symbolic link out of it); an
//! absolute path under the sources root is read under those rules, any other under the assets
//! root's. Without a root every read and every write fails, and the corpus signals an `Error`.
//!
//! The data directory (ADR-T01 F row H5; slice tessera-hood-data) is a third
//! grant, apart from both: `manytalk run --data-dir <dir>` — the directory made when it is
//! missing — and `manytalk test`, with a scratch directory of the run's own ([`ScratchData`]), set
//! [`HostSettings::data_root`] to the directory, opened at the start and held, and the host then
//! submits the seven `data*` primitives under `mt_net::data`'s rules: a path relative to that
//! directory of at most four plain names, checked before any I/O, each opened in the one before it
//! and no symbolic link followed. Every other command grants none, and every `data*` primitive then fails with
//! [`DATA_NOT_GRANTED`]. `run` also locks its directory for the process
//! ([`lock_data_directory`], TESSERA's decision T48): one process per data directory.
//!
//! The key directories (ADR-T01 F row H8; slice tessera-hood-trust) are a
//! fourth, `manytalk run`'s and `manytalk test`'s alone too: [`crate::trust`]. `trust_verify`, the
//! check of a signature by a public key, needs no grant and is every command's.
//!
//! `define_class` (`classDefine`, ADR-021 C.3; slice A11.1) creates a class of any kind through
//! `mt_boot::define_class` from the `ClassDefinitionSpec` the primitive validated: the host
//! translates the spec's vocabulary into the Tonel reader's (`ClassKind`, `InstanceShape`,
//! `EscapeSchema`, `ExportProjectionDecl`, the class-side declarations read by the header's
//! grammar with `mt_boot::runtime_declaration`) and hands a rejection back as its text
//! (`HostError::Compilation`), which the primitive signals as `InvalidDeclaration`;
//! `update_declared_bindings` (`classUpdate`'s added `local`, `dynamic` and `once` class
//! variables) regenerates the class's `initializeDeclaredBindings` and builds the additions'
//! bindings with their region-0 facilities through `mt_boot::update_declared_bindings` (ADR-021
//! F.1, C.8 (a′)).
//!
//! `define_value_class` (`valueClassDeclare`) creates the class through
//! `mt_boot::define_value_class`: `fields` and `equality_key` are Arrays of Symbols
//! (`equality_key` `nil` = every field), `constraints` `nil`, a corpus `Dictionary` (its
//! `array` of Associations) or a sequence of 2-slot `(field, constraint)` pairs; the export
//! projection (ADR-016 §3) `nil`, or the same shapes holding a `#fields` entry (field → kind)
//! and an optional `#limits` entry (limit → SmallInteger), any other key reported to the
//! validation; a rejected declaration makes the primitive fail, and the corpus signals
//! `InvalidDeclaration`.
//!
//! **Outside attempts only** (ADR-019 C.11; WS-T1.4's audit): the host's direct heap accesses —
//! the `ByteArray` it fills for a socket, file or entropy read, the argument bytes and graphs it
//! reads — serve primitives that are `Forbidden` inside a transaction (*external*, *reflective
//! modification*: §16.6, §28.3), refused by the effect gate before they reach the host; the one
//! host call an attempt can make, `compile_warnings` (`compilerWarnings`, a diagnostic), only
//! reads, through `mt_boot`.
//!
//! # The transcript device
//!
//! The device is a sink. Since M3 the `Transcript` service actor (ADR-017 J) writes every piece
//! of output to it from its turns (the `transcriptWrite` primitive) and fans the same piece out
//! to its subscribers itself — the browser sessions' `SharedQueue`s —, so Rust never routes
//! transcript text to a connection (ADR-008 "Rust serves bytes only"); M2's take buffer and its
//! `transcriptTake` primitive are retired. `transcript_write` feeds two sinks: standard output
//! when `echo` is set (`manytalk run`; a reader that went away ends the command quietly, slice
//! WS-K7's [`crate::output`]), and [`ReportSink::transcript`] unless
//! [`HostSettings::discard_transcript`] is set (`manytalk test` prints it after the run; `manytalk
//! serve` keeps nothing). The commands drain the service before they read the device
//! (`Session::drain_transcript`).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use mt_boot::{
    ImageView, RuntimeClassSpec, RuntimeDeclaration, assemble_method_into_image, class_index_of,
    compile_doit_into_image, compile_method_into_image, define_class, define_value_class,
    doit_warnings_in_image, runtime_declaration, update_declared_bindings,
};
use mt_bytecode::EffectCategory;
use mt_core::{Branch, ClassIndex, Format, Oop, ServiceId};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_interp::{
    ClassDefinitionSpec, ClassSideBinding, CompileRequest, DeclaredBindingsUpdate, DefinedKind,
    DefinedShape, Host, HostCaller, HostError, SchemaDefault,
};
use mt_net::{
    CarrierRole, Carrying, DataKind, DataOperation, DataPath, DataRoot, Handle, MAX_READY_HANDLES,
    Operation, OperationId, Outcome, PendingRule, Reach, ServicePool, SyncNet,
};
use mt_platform::{DirError, FileAccess};
use mt_sched::Scheduler;
use mt_syntax::tonel::{ClassKind, EscapeSchema, ExportProjectionDecl, InstanceShape, StonValue};
use mt_values::Values;

/// Threads of the blocking-service pool the CLI creates on first use. Every wait of the web
/// server is a short-timeout operation (the acceptor's `netAccept`, each connection task's
/// `netRead` poll, ADR-011 H.5), and an operation holds a thread for its whole wait, so the
/// count bounds how many connections wait in parallel before the others queue behind them.
const POOL_THREADS: usize = 4;

/// The primitives of secured connections, of one wait for many handles and of pending places
/// (ADR-T01 F rows H7 and H8, slice tessera-carrier).
const CARRIER_OPERATIONS: [&str; 7] = [
    "netSecure",
    "netCarrier",
    "netExporter",
    "netRekey",
    "netReady",
    "netPending",
    "netOpened",
];

/// A boolean the hosts of every worker and the command share (`get`/`set` as a `Cell`).
#[derive(Debug, Default)]
pub struct Flag(AtomicBool);

impl Flag {
    /// The value.
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// Sets the value.
    pub fn set(&self, value: bool) {
        self.0.store(value, Ordering::Release);
    }
}

/// A value the hosts of every worker and the command share (`borrow`/`borrow_mut` as a
/// `RefCell`, each answering the lock guard).
#[derive(Debug, Default)]
pub struct Shared<T>(Mutex<T>);

impl<T> Shared<T> {
    /// The value, locked.
    pub fn borrow(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The value, locked for writing.
    pub fn borrow_mut(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Where unhandled-exception reports go: standard error, or — while `quiet` is set — only
/// the `last` report, so that an internal send (the result's `printString`) does not print a
/// report the user did not ask for; under `manytalk serve` the reports wait in `pending` for the
/// command to hand them to the `Transcript` service ([`HostSettings::report_to_transcript`]).
/// Shared between the hosts of every worker and the command.
#[derive(Debug, Default)]
pub struct ReportSink {
    /// Whether any report was made.
    pub reported: Flag,
    /// Suppress printing; keep the report in `last`.
    pub quiet: Flag,
    /// The most recent report.
    pub last: Shared<Option<String>>,
    /// Everything written to the transcript.
    pub transcript: Shared<Vec<u8>>,
    /// The reports waiting for the `Transcript` service (ADR-021 D.5), bounded.
    pub pending: Shared<PendingReports>,
}

/// The unhandled-error reports `manytalk serve` has not handed to the `Transcript` service yet
/// (ADR-021 D.5): at most [`PendingReports::LIMIT`], each cut to [`PendingReports::REPORT_BYTES`];
/// the ones beyond the bound are counted, never kept.
#[derive(Debug, Default)]
pub struct PendingReports {
    /// The reports, oldest first.
    pub reports: VecDeque<String>,
    /// How many reports did not fit since the last [`take`](Self::take).
    pub dropped: usize,
}

impl PendingReports {
    /// How many reports wait at most between two deliveries.
    pub const LIMIT: usize = 64;
    /// The longest report kept, in bytes; a longer one is cut at a character boundary and says so.
    pub const REPORT_BYTES: usize = 16 * 1024;

    /// Queues `report`, cut to [`REPORT_BYTES`](Self::REPORT_BYTES), or counts it when the queue is
    /// full.
    pub fn push(&mut self, report: &str) {
        if self.reports.len() >= Self::LIMIT {
            self.dropped += 1;
            return;
        }
        let mut text = report.to_string();
        if text.len() > Self::REPORT_BYTES {
            let mut cut = Self::REPORT_BYTES;
            while !text.is_char_boundary(cut) {
                cut -= 1;
            }
            text.truncate(cut);
            text.push_str("\n  … (the report is cut here)");
        }
        self.reports.push_back(text);
    }

    /// The waiting reports as one text, each on lines of its own, with a line counting the
    /// dropped ones; `None` when nothing waits. Empties the queue.
    pub fn take(&mut self) -> Option<String> {
        if self.reports.is_empty() && self.dropped == 0 {
            return None;
        }
        let mut text = String::new();
        for report in self.reports.drain(..) {
            text.push_str(&report);
            text.push('\n');
        }
        if self.dropped > 0 {
            text.push_str(&format!(
                "manytalk serve: {} more unhandled-error reports were dropped (at most {} wait between two deliveries)\n",
                self.dropped,
                Self::LIMIT
            ));
            self.dropped = 0;
        }
        Some(text)
    }
}

/// Host policy a command may change after the session is wired (shared between the hosts and
/// the command through an `Arc`): whether transcript output is kept, which directories the
/// image may read files from and write Tonel files into, and where unhandled-error reports go. Which
/// addresses it may listen on and connect to is the pool's to hold ([`NetPool::grant`]).
#[derive(Debug, Default)]
pub struct HostSettings {
    /// The Transcript's echo on standard output ended within a line: what the command prints next
    /// has to begin one.
    pub line_open: Flag,
    /// Drop transcript output instead of keeping it in [`ReportSink::transcript`]: set by
    /// `manytalk serve`, whose browser sessions receive the transcript from the `Transcript`
    /// service actor (ADR-017 J) and which would otherwise accumulate every line for the
    /// server's lifetime.
    pub discard_transcript: Flag,
    /// The directory `fileRead` may read from (`--assets-dir`); `None` (the default) refuses
    /// every read outside [`sources_root`](Self::sources_root).
    pub file_root: Shared<Option<PathBuf>>,
    /// The directory whose Tonel files `fileWrite` may write and `fileRead` may read back
    /// (`manytalk serve --sources-dir`, ADR-021 D.6; `mt_net::sources`' rules); `None` (the
    /// default) refuses every write.
    pub sources_root: Shared<Option<PathBuf>>,
    /// Queue unhandled-error reports in [`ReportSink::pending`] for the `Transcript` service
    /// instead of printing them on standard error: set by `manytalk serve` once the listener
    /// serves (ADR-021 D.5), so that a callback's unhandled error shows in the Transcript tool,
    /// where the user is; `run` and `test` keep standard error.
    pub report_to_transcript: Flag,
    /// Copy every piece of Transcript output to standard error: set by `manytalk mcp` (ADR-035
    /// C.3), whose standard output carries the endpoint's messages alone.
    pub transcript_to_stderr: Flag,
    /// The line channel `stdioReadLine` and `stdioWriteLine` reach: granted by `manytalk mcp`
    /// alone (ADR-035 C.3; [`crate::channel`]); `None` (the default) refuses both.
    pub channel: Shared<Option<Arc<crate::channel::Channel>>>,
    /// The project's change journal (ADR-035 J.3; slice WS-RJ1; [`crate::journal`]): granted by
    /// `manytalk mcp --project` and `serve --project --mcp`; `None` (the default) refuses `fileAppend`, the snapshots
    /// and the journal's reads. While one is granted, every `fileWrite` into the sources root is
    /// followed, so that the rewind's detection knows what the root should hold (J.7).
    pub journal: Shared<Option<Arc<crate::journal::Journal>>>,
    /// The sources root's bases (ADR-035 K.7, K.8; slice WS-MV5; [`crate::sources`]): set with
    /// [`sources_root`](Self::sources_root) by `serve` and `mcp`, so that every `fileWrite` into
    /// the root is compared with what the image last read or wrote there — refused with a
    /// conflict when the file changed since —, and refused in a process that reads the project
    /// only; `None` (the default) compares nothing.
    pub sources: Shared<Option<Arc<crate::sources::Sources>>>,
    /// The one process the channel is granted to: `manytalk mcp`'s serving process, whose
    /// endpoint reads and writes the lines (the slice review's m1). Every other process — an
    /// evaluation, a browser tab's session, a test — is refused both primitives before effect
    /// ([`mt_interp::Host::admits`]), so that none forges a message to the client or takes one of
    /// its requests.
    pub channel_owner: Shared<Option<u64>>,
    /// Who holds each socket handle the image opened, accepted or connected (slice WS-MV3b, its
    /// review's M1; [`NetOwners`]): every net primitive on a handle is refused to any other caller.
    pub net_owners: Shared<NetOwners>,
    /// The data directory the `data*` primitives reach (ADR-T01 F row H5; slice
    /// tessera-hood-data), opened when the process starts and held:
    /// granted by `manytalk run --data-dir <dir>` ([`data_directory`]) and by `manytalk test`, a
    /// scratch directory of the run's own ([`ScratchData`]); `None` (the default) under every
    /// other command, which refuses them all with [`DATA_NOT_GRANTED`].
    pub data_root: Shared<Option<DataRoot>>,
    /// The directories of private keys and of secrets the `trust*` primitives use (ADR-T01 F row
    /// H8; slice tessera-hood-trust; [`crate::trust`]): granted by `manytalk
    /// run --keys-dir <dir>` and `--secrets-dir <dir>` and by `manytalk test`, scratch ones of the
    /// run's own ([`ScratchData`]); `None` (the default) under every other command.
    pub trust: Shared<Option<Arc<crate::trust::Grant>>>,
}

/// The holders of the image's socket handles (slice WS-MV3b, its review's M1). `mt-net` numbers
/// its handles 1, 2, 3, … in one namespace, and before this table every process could use any of
/// them — an evaluation took the web server's page requests from its listener and wrote frames
/// into a tab's socket. Now a handle is held by the caller ([`mt_interp::HostCaller`]) that opened
/// (`netListen`), accepted (`netAccept`) or connected (`netConnect`, ADR-T01 F row H4) it — an
/// actor's turns as the actor, so that the listener actor's every turn holds its listener — and
/// every primitive on it from another caller is refused before effect, as `admits` refuses the
/// stdio channel. A holder passes a handle on as a capability: `netHandOver` answers a fresh key
/// of 16 bytes of operating-system entropy, and the caller that presents it with `netClaim` holds
/// the handle from then on, the key spent — the listener actor's init turn claims the listener its
/// spawner bound, a connection task the connection the listener accepted, a durable session the
/// socket another connection task hands it. A handle the table never saw — one the host itself
/// bound and handed to the image — is held by its first caller.
#[derive(Debug, Default)]
pub struct NetOwners {
    holders: HashMap<u64, HostCaller>,
    keys: HashMap<u64, Vec<u8>>,
}

impl NetOwners {
    /// Whether `caller` may use `handle`: its holder, or the first caller of a handle never seen.
    fn admits(&mut self, handle: Handle, caller: Option<HostCaller>) -> bool {
        let Some(caller) = caller else {
            // A call that no primitive made (the host's own, its tests): nobody to refuse.
            return true;
        };
        *self.holders.entry(handle.0).or_insert(caller) == caller
    }

    /// `caller` holds `handle` from now on (it opened, accepted, connected or claimed it).
    fn hold(&mut self, handle: Handle, caller: Option<HostCaller>) {
        if let Some(caller) = caller {
            self.holders.insert(handle.0, caller);
        }
    }

    /// The handle is gone (`netClose`).
    fn forget(&mut self, handle: Handle) {
        self.holders.remove(&handle.0);
        self.keys.remove(&handle.0);
    }

    /// `key` offered for `handle`, the one its holder handed out last; spent by a claim.
    fn offer(&mut self, handle: Handle, key: Vec<u8>) {
        self.keys.insert(handle.0, key);
    }

    /// Whether `key` is the one offered for `handle`, compared in constant time; a match spends it
    /// and makes `caller` the holder.
    fn claim(&mut self, handle: Handle, key: &[u8], caller: Option<HostCaller>) -> bool {
        let Some(offered) = self.keys.get(&handle.0) else {
            return false;
        };
        let same = offered.len() == key.len()
            && offered
                .iter()
                .zip(key)
                .fold(0u8, |diff, (a, b)| diff | (a ^ b))
                == 0;
        if same {
            self.keys.remove(&handle.0);
            self.hold(handle, caller);
        }
        same
    }
}

impl HostSettings {
    /// The file `fileRead` may read for the image's `path`: an absolute path under the sources
    /// root (`--sources-dir`) names one of its Tonel files, which must exist (`mt_net::sources`'
    /// rules); any other path is resolved against the assets root (`--assets-dir`), which it must
    /// not leave. Without a root, or outside it, the read is refused.
    pub fn readable_file(&self, path: &str) -> Result<PathBuf, HostError> {
        let path = image_path(path);
        let path = path.as_path();
        if let Some(sources) = self.sources_root.borrow().as_deref()
            && path.is_absolute()
            && path.starts_with(sources)
        {
            let file = mt_net::source_file(sources, path).map_err(io)?;
            return if file.file_exists {
                Ok(file.path)
            } else {
                Err(HostError::Io("the source file does not exist".to_string()))
            };
        }
        let root = self.file_root.borrow();
        let Some(root) = root.as_deref() else {
            return Err(HostError::Io(
                "file access is not granted to this image (serve --assets-dir grants it)"
                    .to_string(),
            ));
        };
        let file = resolve_under(root, path)?;
        Ok(file)
    }

    /// The file `fileWrite` may write for the image's `path` (ADR-021 D.6): one of the Tonel
    /// files of the sources root's package directories under `mt_net::sources`' rules — the path
    /// absolute under the canonical root or relative to it, exactly `<Package>/<Class>.class.st`,
    /// `<Package>/<Class>.extension.st` or `<Package>/package.st`, no symbolic link out of the
    /// root. Without `--sources-dir` every write is refused.
    pub fn writable_file(&self, path: &str) -> Result<PathBuf, HostError> {
        let root = self.sources_root.borrow();
        let Some(root) = root.as_deref() else {
            return Err(HostError::Io(
                "writing files is not granted to this image (serve --sources-dir grants it)"
                    .to_string(),
            ));
        };
        let file = mt_net::source_file(root, &image_path(path)).map_err(io)?;
        Ok(file.path)
    }
}

/// `addr` when `netConnect` may connect to it (TESSERA's decisions T32 and T70), decided
/// before any attempt: when it is among the addresses granted when the process started
/// ([`NetPool::grant`]), or a loopback one to which a listener of `pool` is bound now (a listener
/// this process holds, whichever process of the image bound it —
/// [`mt_net::ServicePool::listens_on`] —, or the host adopted); refused with
/// [`CONNECT_NOT_GRANTED`] otherwise, which the primitive fails with — not `nil`, which says "not
/// now, try again", where an address refused so is never reached. An own listener beyond loopback
/// admits no connect: `--listen` says who may come in, `--connect` where the image goes.
///
/// A listener counts while it is open, from the `netListen` that bound it until the `netClose` of
/// it: once closed, its port is no longer the process's — another program may bind it the next
/// moment —, and a connect to it is refused unless the port is granted. The look is one, before the
/// attempt: a listener closed between the look and the attempt leaves the attempt to the operating
/// system, which refuses it (`nil`) unless another program took the port in that moment.
pub fn connectable(addr: SocketAddr, pool: &ServicePool) -> Result<SocketAddr, HostError> {
    if pool.grants_connect(addr) || (addr.ip().is_loopback() && pool.listens_on(addr)) {
        Ok(addr)
    } else {
        Err(HostError::Io(CONNECT_NOT_GRANTED.to_string()))
    }
}

/// Why `netConnect` refuses an address (TESSERA's decisions T32 and T70): the primitive
/// fails, and `NetSocket class`'s body signals `NetError` naming the same rule.
pub const CONNECT_NOT_GRANTED: &str = "connecting to this address and port is not granted to this image: it connects to the loopback ports its own open listeners are bound to and to what manytalk run --connect grants";

/// Why the `data*` primitives are refused without a data directory (ADR-T01 F row H5): the
/// primitive fails, and `SystemData`'s body signals `SystemDataError`.
pub const DATA_NOT_GRANTED: &str = "no data directory is granted to this image: manytalk run --data-dir <dir> grants one, and manytalk test a scratch directory of its run";

/// The data directory `manytalk run --data-dir <dir>` grants (ADR-T01 F row H5): `dir` made when
/// it is missing, its parents too, made canonical and opened. Every operation starts from the
/// open directory, held for the process's life, so that a link put on the way later changes
/// nothing. A path that cannot be made or opened, or is no directory, is the command's error.
pub fn data_directory(dir: &Path) -> Result<DataRoot, String> {
    let refuse = |why: String| format!("--data-dir {}: {why}", dir.display());
    let canonical = std::fs::create_dir_all(dir)
        .and_then(|()| dir.canonicalize())
        .map_err(|error| refuse(error.to_string()))?;
    if !canonical.is_dir() {
        return Err(refuse("not a directory".to_string()));
    }
    DataRoot::open(&canonical).map_err(|error| refuse(error.message))
}

/// The name of a data directory's lock file (TESSERA's decision T48; ADR-T01 F row
/// H5). `+` is no character of the image's data paths (`[A-Za-z0-9._-]`), so the image can never
/// name the file — read, replace or delete it — and `dataList` leaves it out.
pub const DATA_LOCK_NAME: &str = ".manytalk+lock";

/// The lock of a data directory ([`lock_data_directory`]). Dropping it gives the lock back itself,
/// and does not leave that to the closing of the file: a process that is being started has a copy of
/// the file until its program runs, and the lock would stay as long.
#[derive(Debug)]
pub struct DataLock(std::fs::File);

impl Drop for DataLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Takes the exclusive lock of the data directory `root`, as [`data_directory`] opened it, for
/// this process (TESSERA's decision T48): two processes over one voter's state could
/// vote twice in one term (TESSERA §2.1). The lock file ([`DATA_LOCK_NAME`]) is an entry of the
/// open directory, made when it is missing and opened for reading and writing, since Windows locks
/// no file opened for append alone. It is locked without waiting, by `File::try_lock`: `flock` with
/// `LOCK_EX | LOCK_NB` on Unix (Linux and macOS), `LockFileEx` with
/// `LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY` on Windows. The lock is held until the
/// answer is dropped — the process's life, when the caller keeps it —, and the operating system
/// releases it when the process ends, however it ends: a node killed and restarted over its
/// directory takes it again, with nothing to clean up. A directory another process holds, by
/// whatever path, is the command's error; so is a lock file that is a link or no file, and a file
/// system that cannot lock. Errors name the directory as it was given, `given`, as
/// [`data_directory`]'s do (a canonical path reads `\\?\C:\…` on Windows).
pub fn lock_data_directory(root: &DataRoot, given: &Path) -> Result<DataLock, String> {
    let refuse = |why: String| format!("--data-dir {}: {why}", given.display());
    let file = root
        .dir()
        .file(DATA_LOCK_NAME, FileAccess::ReadWrite)
        .map_err(|error| {
            refuse(match error {
                DirError::Io(error) => format!("its lock file {DATA_LOCK_NAME}: {error}"),
                _ => format!("its lock file {DATA_LOCK_NAME} is not a file"),
            })
        })?;
    match file.try_lock() {
        Ok(()) => Ok(DataLock(file)),
        Err(std::fs::TryLockError::WouldBlock) => Err(refuse(
            "in use by another process: one process per data directory".to_string(),
        )),
        Err(std::fs::TryLockError::Error(error)) => Err(refuse(format!("cannot lock it: {error}"))),
    }
}

/// The scratch data directory `manytalk test` grants every run (ADR-T01 F row H5): made fresh in
/// the system's temporary directory when the run starts — `manytalk-data-<pid>-<n>`, created
/// exclusively, owner-only on Unix — and removed with everything in it when the guard is dropped,
/// at the run's end, or when a reader of the run's output that went away ends the process at once
/// (the hook of [`crate::output::before_broken_pipe_exit`], slice WS-K7). One directory for the
/// whole run: the run's tests and seeds share one session, and so the directory, as they share the
/// image's other state; a test that uses it names its own files and removes them. A process has
/// one such guard at a time: the hook is one.
///
/// Beside it stand the run's scratch key directories (ADR-T01 F row H8; slice tessera-hood-trust),
/// `manytalk-data-<pid>-<n>-keys` and `-secrets`, made and removed with it and granted as
/// `run --keys-dir` and `--secrets-dir` grant theirs.
#[derive(Debug)]
pub struct ScratchData {
    path: PathBuf,
    root: DataRoot,
    /// Dropped before the directories are removed: it holds their lock files open.
    trust: Option<Arc<crate::trust::Grant>>,
}

impl ScratchData {
    /// A fresh directory, canonical.
    pub fn create() -> Result<Self, String> {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        let mut attempt = 0u32;
        loop {
            let path = base.join(format!("manytalk-data-{pid}-{attempt}"));
            match owner_only_directory(&path) {
                Ok(()) => {
                    let unusable = |error: String| {
                        let _ = std::fs::remove_dir(&path);
                        format!("cannot make the scratch data directory: {error}")
                    };
                    let canonical = path.canonicalize().map_err(|e| unusable(e.to_string()))?;
                    let root = DataRoot::open(&canonical).map_err(|e| unusable(e.message))?;
                    let path = canonical;
                    let removed = Self::directories(&path);
                    let trust = Self::trust_directories(&removed).map_err(|error| {
                        for directory in &removed {
                            let _ = std::fs::remove_dir_all(directory);
                        }
                        format!("cannot make the scratch key directories: {error}")
                    })?;
                    crate::output::before_broken_pipe_exit(Some(Box::new(move || {
                        for directory in &removed {
                            let _ = std::fs::remove_dir_all(directory);
                        }
                    })));
                    return Ok(Self { path, root, trust });
                }
                // A directory a run of an earlier process of this pid left (it was stopped):
                // another name.
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && attempt < 64 => {
                    attempt += 1;
                }
                Err(error) => {
                    return Err(format!("cannot make the scratch data directory: {error}"));
                }
            }
        }
    }

    /// The data directory's path and the key directories' beside it, all of the guard's.
    fn directories(path: &Path) -> [PathBuf; 3] {
        let beside = |what: &str| {
            let mut name = path.file_name().unwrap_or_default().to_os_string();
            name.push(what);
            path.with_file_name(name)
        };
        [path.to_path_buf(), beside("-keys"), beside("-secrets")]
    }

    /// Makes and opens the key directories among `directories`, each fresh: what an earlier
    /// process of this pid left there is removed, since its data directory is gone.
    fn trust_directories(
        directories: &[PathBuf; 3],
    ) -> Result<Option<Arc<crate::trust::Grant>>, String> {
        let [data, keys, secrets] = directories;
        for directory in [keys, secrets] {
            let _ = std::fs::remove_dir_all(directory);
            owner_only_directory(directory).map_err(|error| error.to_string())?;
        }
        crate::trust::Grant::open(Some(keys), Some(secrets), Some(data))
    }

    /// The canonical path of the data directory.
    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every directory the guard removes.
    pub fn paths(&self) -> [PathBuf; 3] {
        Self::directories(&self.path)
    }

    /// Grants the session of `settings` the data directory and the key directories.
    pub fn grant(&self, settings: &HostSettings) {
        *settings.data_root.borrow_mut() = Some(self.root());
        *settings.trust.borrow_mut() = self.trust.clone();
    }

    /// The open directory, as a session is granted it.
    pub fn root(&self) -> DataRoot {
        self.root.clone()
    }
}

/// Makes the directory `path`, which must not exist: owner-only on Unix (mode 0700), the
/// temporary directory's default elsewhere.
#[cfg(unix)]
fn owner_only_directory(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(path)
}

/// Makes the directory `path`, which must not exist (see the Unix twin).
#[cfg(not(unix))]
fn owner_only_directory(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir(path)
}

impl Drop for ScratchData {
    fn drop(&mut self) {
        crate::output::before_broken_pipe_exit(None);
        self.trust = None;
        for directory in self.paths() {
            if let Err(error) = std::fs::remove_dir_all(&directory)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                errln!(
                    "manytalk test: cannot remove the scratch directory {}: {error}",
                    directory.display()
                );
            }
        }
    }
}

/// The path the image names to `fileRead` or `fileWrite`, as the host reads it. The corpus joins
/// paths with `'/'` (`HttpRequestHandler`'s assets, `SourcesWriter`), and the granted roots it is
/// given are canonical — on Windows verbatim paths (`\\?\C:\…`), under whose prefix `/` separates
/// nothing, neither for `std::path` nor for the file system. So on Windows every `/` becomes `\`,
/// a character no Windows file name may hold, before the rules apply (ADR-024 B.5); elsewhere the
/// path is taken as it is.
fn image_path(path: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.replace('/', "\\"))
    } else {
        PathBuf::from(path)
    }
}

/// The one blocking-service pool of a session, shared by the hosts of every worker and created
/// on first use with the scheduler as its completion waker: the waker of the operations
/// processes park on, which `submit` submits; `net_operation`'s synchronous ones bypass it
/// (`mt_net::SyncNet`; ADR-011 notes "WS-K6").
#[derive(Default)]
pub struct NetPool(OnceLock<SyncNet>);

impl NetPool {
    /// Adopts a listener the host bound (ADR-035 J.6, slice WS-RJ2; [`SyncNet::adopt_listener`]):
    /// its handle and port.
    pub fn adopt_listener(
        &self,
        sched: &Arc<Scheduler>,
        listener: std::net::TcpListener,
        handshake: Option<mt_net::Handshake>,
    ) -> Result<(u64, u16), mt_net::NetError> {
        let (handle, port) = self.get(sched).adopt_listener(listener, handshake)?;
        Ok((handle.0, port))
    }

    /// Holds every listener `netListen` binds from now on to `rule`, `None` to none (slice
    /// WS-RJ3; [`mt_net::ServicePool::admit_listens`]).
    pub fn admit_listens(&self, sched: &Arc<Scheduler>, rule: Option<mt_net::AdmissionRule>) {
        self.get(sched).pool().admit_listens(rule);
    }

    /// Grants the image the addresses of `reach` (TESSERA's decisions T32 and T70;
    /// [`mt_net::ServicePool::grant`]): `manytalk run`'s `--listen` and `--connect`, before anything
    /// runs.
    pub fn grant(&self, sched: &Arc<Scheduler>, reach: Reach) {
        self.get(sched).pool().grant(reach);
    }

    fn get(&self, sched: &Arc<Scheduler>) -> &SyncNet {
        self.0.get_or_init(|| {
            let sched = Arc::clone(sched);
            let net = SyncNet::new(POOL_THREADS);
            net.pool()
                .completions()
                .set_waker(Box::new(move |id: OperationId| {
                    sched.service_completed(ServiceId(id.0));
                }));
            // ADR-T01 F row H8 (slice tessera-carrier): what `netSecure` gives a connection.
            net.pool()
                .carry_with(Arc::new(mt_trust::carrier::Pair::default()));
            net
        })
    }
}

/// The CLI host: one per worker (`Interpreter::sibling`), all over the session's shared
/// values, sinks, settings and service pool.
pub struct CliHost {
    values: Arc<Values>,
    primitive_effects: BTreeMap<String, EffectCategory>,
    echo: bool,
    reports: Arc<ReportSink>,
    settings: Arc<HostSettings>,
    sched: Arc<Scheduler>,
    net: Arc<NetPool>,
    /// Who runs the host primitive being served ([`Host::caller`]; slice WS-MV3b).
    caller: Option<HostCaller>,
}

impl CliHost {
    /// A host over the image's values; `echo` copies the transcript to standard output;
    /// `reports` receives unhandled-exception reports; `settings` is the policy the command
    /// may adjust later; `sched` is woken when a submitted operation completes; `net` is the
    /// service pool shared with the hosts of the other workers.
    pub fn with_pool(
        values: Arc<Values>,
        primitive_effects: BTreeMap<String, EffectCategory>,
        echo: bool,
        reports: Arc<ReportSink>,
        settings: Arc<HostSettings>,
        sched: Arc<Scheduler>,
        net: Arc<NetPool>,
    ) -> Self {
        Self {
            values,
            primitive_effects,
            echo,
            reports,
            settings,
            sched,
            net,
            caller: None,
        }
    }

    /// The service pool, created on first use with the scheduler as its completion waker.
    fn net(&self) -> &SyncNet {
        self.net.get(&self.sched)
    }

    /// The line channel `manytalk mcp` granted (ADR-035 C.3), or the refusal every other command
    /// answers.
    fn channel(&self) -> Result<Arc<crate::channel::Channel>, HostError> {
        self.settings.channel.borrow().clone().ok_or_else(|| {
            HostError::Io(
                "the stdio channel is not granted to this image (manytalk mcp grants it)"
                    .to_string(),
            )
        })
    }

    /// The change journal `manytalk mcp --project` granted (ADR-035 J.3), or the refusal every
    /// other command answers.
    fn journal(&self) -> Result<Arc<crate::journal::Journal>, HostError> {
        self.settings.journal.borrow().clone().ok_or_else(|| {
            HostError::Io(
                "the change journal is not granted to this image (manytalk mcp --project and serve --project --mcp grant it)"
                    .to_string(),
            )
        })
    }

    /// The sources root's bases (ADR-035 K.8), or the refusal of a command that granted none.
    fn sources(&self) -> Result<Arc<crate::sources::Sources>, HostError> {
        self.settings.sources.borrow().clone().ok_or_else(|| {
            HostError::Io(
                "no sources root is granted to this image (--project and --sources-dir grant one)"
                    .to_string(),
            )
        })
    }

    /// The text of a byte-object argument.
    fn text_of(heap: &Heap, oop: Oop) -> Result<String, HostError> {
        String::from_utf8(bytes_of(heap, oop)?).map_err(|_| HostError::Unsupported)
    }

    /// The operation a suspending primitive submits (`args[0]` is the receiver).
    fn operation(&self, heap: &Heap, op: &str, args: &[Oop]) -> Result<Operation, HostError> {
        let arg = |i: usize| args.get(i).copied().ok_or(HostError::Unsupported);
        Ok(match op {
            "netAccept" => Operation::Accept {
                listener: self.held(arg(1)?)?,
                timeout: timeout(heap, arg(2)?)?,
            },
            // ADR-T01 F row H4: what it connects to must be granted (T32, T70: an own listener's
            // port, or what `run --connect` names).
            "netConnect" => {
                let (addr, timeout) = self.connect_arguments(heap, args)?;
                Operation::Connect { addr, timeout }
            }
            "netConnectBegin" => {
                let (addr, timeout) = self.connect_arguments(heap, args)?;
                Operation::Begin { addr, timeout }
            }
            "netRead" => Operation::Read {
                connection: self.held(arg(1)?)?,
                max: usize::try_from(integer(arg(2)?)?).map_err(|_| HostError::Unsupported)?,
                timeout: timeout(heap, arg(3)?)?,
            },
            "netWrite" => Operation::Write {
                connection: self.held(arg(1)?)?,
                bytes: bytes_of(heap, arg(2)?)?,
                timeout: timeout(heap, arg(3)?)?,
            },
            "fileRead" => {
                let path = String::from_utf8(bytes_of(heap, arg(1)?)?)
                    .map_err(|_| HostError::Unsupported)?;
                Operation::ReadFile {
                    path: self.settings.readable_file(&path)?,
                }
            }
            "fileWrite" => {
                let path = String::from_utf8(bytes_of(heap, arg(1)?)?)
                    .map_err(|_| HostError::Unsupported)?;
                Operation::WriteFile {
                    path: self.settings.writable_file(&path)?,
                    bytes: bytes_of(heap, arg(2)?)?,
                }
            }
            // ADR-T01 F row H5: the data directory's seven, under its grant.
            "dataAppend" | "dataRead" | "dataSize" | "dataList" | "dataDelete" | "dataReplace"
            | "dataTruncate" => self.data_operation(heap, op, args)?,
            // ADR-T01 F row H8: the trust suite's nine, under their grants.
            op if crate::trust::is_operation(op) => {
                Operation::Hosted(self.trust_operation(heap, op, args)?)
            }
            op if CARRIER_OPERATIONS.contains(&op) => self.carrier_operation(heap, op, args)?,
            _ => return Err(HostError::Unsupported),
        })
    }

    /// The operation on secured connections, on many handles or on pending places that `op`, one of
    /// [`CARRIER_OPERATIONS`], names for `args` (ADR-T01 F rows H7 and H8, slice tessera-carrier):
    /// every handle among them the caller's own.
    fn carrier_operation(
        &self,
        heap: &Heap,
        op: &str,
        args: &[Oop],
    ) -> Result<Operation, HostError> {
        let arg = |i: usize| args.get(i).copied().ok_or(HostError::Unsupported);
        Ok(match op {
            "netReady" => {
                let list = arg(1)?;
                if !list.is_reference() || heap.format(list) != Format::Pointers {
                    return Err(HostError::Unsupported);
                }
                let count = heap.logical_len(list);
                if count > MAX_READY_HANDLES {
                    return Err(HostError::Unsupported);
                }
                Operation::Ready {
                    handles: (0..count)
                        .map(|i| self.held(heap.slot(list, i)))
                        .collect::<Result<_, _>>()?,
                    timeout: timeout(heap, arg(2)?)?,
                }
            }
            "netPending" => Operation::Pending {
                listener: self.held(arg(1)?)?,
                rule: PendingRule::new(
                    usize::try_from(integer(arg(2)?)?).map_err(|_| HostError::Unsupported)?,
                    Duration::from_millis(millis(arg(3)?)?),
                )
                .map_err(io)?,
            },
            _ => {
                let connection = self.held(arg(1)?)?;
                match op {
                    "netSecure" => Operation::Secure {
                        connection,
                        role: match bytes_of(heap, arg(2)?)?.as_slice() {
                            b"initiator" => CarrierRole::Initiator,
                            b"responder" => CarrierRole::Responder,
                            _ => return Err(HostError::Unsupported),
                        },
                    },
                    "netCarrier" => Operation::Carrier { connection },
                    "netExporter" => Operation::Exporter {
                        connection,
                        context: bytes_of(heap, arg(2)?)?
                            .try_into()
                            .map_err(|_| HostError::Unsupported)?,
                    },
                    "netRekey" => Operation::Rekey { connection },
                    "netOpened" => Operation::Opened { connection },
                    _ => return Err(HostError::Unsupported),
                }
            }
        })
    }

    /// The data-directory operation `op` names for `args` (ADR-T01 F row H5; `args[0]` is the
    /// receiver): refused without a grant ([`DATA_NOT_GRANTED`]); the path checked under
    /// `mt_net::data`'s rules and the numbers in range, before any I/O; against the open directory
    /// granted ([`HostSettings::data_root`]).
    fn data_operation(&self, heap: &Heap, op: &str, args: &[Oop]) -> Result<Operation, HostError> {
        let arg = |i: usize| args.get(i).copied().ok_or(HostError::Unsupported);
        let size = |i: usize| -> Result<u64, HostError> {
            u64::try_from(integer(arg(i)?)?).map_err(|_| HostError::Unsupported)
        };
        let root = self
            .settings
            .data_root
            .borrow()
            .clone()
            .ok_or_else(|| HostError::Io(DATA_NOT_GRANTED.to_string()))?;
        let path = DataPath::parse(&Self::text_of(heap, arg(1)?)?).map_err(io)?;
        let kind = match op {
            "dataAppend" => DataKind::Append {
                bytes: bytes_of(heap, arg(2)?)?,
                sync: integer(arg(3)?)? != 0,
            },
            "dataRead" => DataKind::Read {
                offset: size(2)?,
                count: usize::try_from(integer(arg(3)?)?).map_err(|_| HostError::Unsupported)?,
            },
            "dataSize" => DataKind::Size,
            "dataList" => DataKind::List,
            "dataDelete" => DataKind::Delete,
            "dataReplace" => DataKind::Replace {
                bytes: bytes_of(heap, arg(2)?)?,
            },
            "dataTruncate" => DataKind::Truncate { size: size(2)? },
            _ => return Err(HostError::Unsupported),
        };
        Ok(Operation::Data(
            DataOperation::new(root, path, kind).map_err(io)?,
        ))
    }

    /// The operation on a key or a secret `op` names for `args` (ADR-T01 F row H8;
    /// [`crate::trust`]), under the directories granted.
    fn trust_operation(
        &self,
        heap: &Heap,
        op: &str,
        args: &[Oop],
    ) -> Result<mt_net::HostedOperation, HostError> {
        let grant = self.settings.trust.borrow().clone();
        crate::trust::operation(grant, heap, op, args)
    }

    /// Where a connect goes and how long it is tried, from `args` of `netConnect` (`args[0]` the
    /// receiver): a port of `127.0.0.1`, or an address and a port, the port 1 to 65535; then the
    /// time. Refused before any attempt when it is not granted ([`connectable`]).
    fn connect_arguments(
        &self,
        heap: &Heap,
        args: &[Oop],
    ) -> Result<(SocketAddr, Option<Duration>), HostError> {
        let (addr, millis) = match args {
            [_, port, millis] => (loopback(connect_port(*port)?), *millis),
            [_, address, port, millis] => (
                SocketAddr::new(address_of(heap, *address)?, connect_port(*port)?),
                *millis,
            ),
            _ => return Err(HostError::Unsupported),
        };
        Ok((
            connectable(addr, self.net().pool())?,
            timeout(heap, millis)?,
        ))
    }

    /// The handle `oop` names, when the caller holds it ([`NetOwners`]; slice WS-MV3b, its
    /// review's M1); refused before effect otherwise, as every other caller's use is.
    fn held(&self, oop: Oop) -> Result<Handle, HostError> {
        let handle = handle(oop)?;
        if self
            .settings
            .net_owners
            .borrow()
            .admits(handle, self.caller)
        {
            Ok(handle)
        } else {
            Err(HostError::Io(
                "the socket handle is not this process's: it is held by the process that opened, accepted, connected or claimed it".to_string(),
            ))
        }
    }

    /// A completion's outcome as the primitive's answer.
    fn answer(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        outcome: Outcome,
    ) -> Result<Oop, HostError> {
        let nil = heap.nil();
        match outcome {
            Outcome::Accepted { connection, .. } => {
                // The caller that accepted holds the connection (slice WS-MV3b).
                self.settings
                    .net_owners
                    .borrow()
                    .hold(connection, self.caller);
                small(connection.0)
            }
            Outcome::Connected { connection } => {
                // The caller that connected holds the connection, as one that accepted does
                // (ADR-T01 F row H4; slice WS-MV3b).
                self.settings
                    .net_owners
                    .borrow()
                    .hold(connection, self.caller);
                small(connection.0)
            }
            // A refusal or a connection not made in time: a peer that is down is normal, and
            // the caller tries again (ADR-T01 F row H4).
            Outcome::AcceptTimedOut
            | Outcome::ReadTimedOut
            | Outcome::ConnectRefused
            | Outcome::ConnectTimedOut => Ok(nil),
            Outcome::Data(bytes) | Outcome::FileContents(bytes) | Outcome::Entropy(bytes) => {
                self.byte_array(heap, roots, &bytes)
            }
            Outcome::Written(count) | Outcome::FileWritten(count) => small(count as u64),
            Outcome::Listening { listener, .. } => small(listener.0),
            Outcome::LocalPort(port) => small(u64::from(port)),
            Outcome::MonotonicMillis(ms) | Outcome::WallMillis(ms) => small(ms),
            Outcome::ContinuousMicros(micros) => small(micros),
            Outcome::ShutDown | Outcome::Closed | Outcome::Slept => Ok(nil),
            // ADR-T01 F row H5: the data directory's answers.
            Outcome::DataWritten(size) | Outcome::DataSize(Some(size)) => small(size),
            Outcome::DataSize(None) => Ok(nil),
            Outcome::DataDeleted(removed) => small(u64::from(removed)),
            Outcome::DataEntries(entries) => {
                self.byte_array(heap, roots, data_listing(&entries).as_bytes())
            }
            // ADR-T01 F row H8: the trust suite's answers.
            Outcome::HostedBytes(Some(bytes)) => self.byte_array(heap, roots, &bytes),
            Outcome::HostedBytes(None) | Outcome::HostedDone => Ok(nil),
            Outcome::HostedTruth(truth) => small(u64::from(truth)),
            // ADR-T01 F rows H7 and H8, slice tessera-carrier.
            Outcome::Secured | Outcome::Rekeyed | Outcome::Held | Outcome::Opened => Ok(nil),
            Outcome::Carrying(Carrying::Handshaking) => Ok(nil),
            Outcome::Carrying(Carrying::Secured) => small(1),
            Outcome::Carrying(Carrying::Plain) => small(0),
            Outcome::Carrying(Carrying::NotMade) => small(2),
            Outcome::Binding(binding) => self.byte_array(heap, roots, &binding),
            Outcome::Ready(places) => {
                let places: Vec<u8> = places.into_iter().flat_map(u16::to_be_bytes).collect();
                self.byte_array(heap, roots, &places)
            }
        }
    }

    /// A completed `ByteArray` value holding `bytes`.
    fn byte_array(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        bytes: &[u8],
    ) -> Result<Oop, HostError> {
        let class = byte_array_class(heap)?;
        let worker = heap.worker();
        let oop = heap
            .alloc(
                worker,
                roots,
                AllocRequest::bytes(class, bytes.len()).in_branch(Branch::Value),
            )
            .map_err(|e| HostError::Io(e.to_string()))?;
        heap.set_bytes(oop, bytes);
        self.values
            .complete_bytes(heap, oop)
            .map_err(|e| HostError::Io(e.to_string()))?;
        Ok(oop)
    }
}

/// A data directory's entries as `dataList` answers them (ADR-T01 F row H5): a line per entry,
/// each ending in a line feed, a directory's name followed by `/` — neither of which a name the
/// rules admit holds —, in the order given (bytewise).
fn data_listing(entries: &[(String, bool)]) -> String {
    let mut text = String::new();
    for (name, directory) in entries {
        text.push_str(name);
        if *directory {
            text.push('/');
        }
        text.push('\n');
    }
    text
}

/// Transcript bytes for a terminal or a log: Smalltalk's `Character cr`, a bare carriage return,
/// becomes a line feed (a CR LF pair stays as it is).
fn line_feeds(bytes: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(bytes.len());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte == b'\r' && bytes.get(i + 1) != Some(&b'\n') {
            text.push(b'\n');
        } else {
            text.push(*byte);
        }
    }
    text
}

fn byte_array_class(heap: &Heap) -> Result<ClassIndex, HostError> {
    let view = ImageView::new(heap).map_err(|e| HostError::Io(e.to_string()))?;
    view.kernel_class("ByteArray")
        .and_then(|c| class_index_of(&view, c))
        .ok_or_else(|| HostError::Io("the image has no ByteArray class".to_string()))
}

/// The `array` slot of a corpus `HashedCollection` (`Dictionary`, `Set`), or `None` when
/// `oop` is not one.
fn hashed_collection_array(heap: &Heap, oop: Oop) -> Option<Oop> {
    let view = ImageView::new(heap).ok()?;
    let class = view.class_of(oop)?;
    let chain = view.superclass_chain(class);
    if !chain
        .iter()
        .any(|c| view.class_name(*c).as_deref() == Some("HashedCollection"))
    {
        return None;
    }
    let position = chain
        .iter()
        .flat_map(|c| view.instance_variable_names(*c))
        .position(|name| name == "array")?;
    view.slot(oop, position)
}

pub(crate) fn integer(oop: Oop) -> Result<i64, HostError> {
    oop.small_integer_value().ok_or(HostError::Unsupported)
}

fn handle(oop: Oop) -> Result<Handle, HostError> {
    u64::try_from(integer(oop)?)
        .map(Handle)
        .map_err(|_| HostError::Unsupported)
}

/// The port `netConnect` connects to: 1 to 65535 (ADR-T01 F row H4); anything else fails the
/// primitive, whose body signals `NetError`.
fn connect_port(oop: Oop) -> Result<u16, HostError> {
    match u16::try_from(integer(oop)?) {
        Ok(port) if port != 0 => Ok(port),
        _ => Err(HostError::Unsupported),
    }
}

/// `127.0.0.1` at `port`: what a port without an address names (ADR-008).
pub(crate) fn loopback(port: u16) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, port))
}

/// The address `oop` names, a String such as `192.0.2.7` or `2001:db8::7`: a literal one that one
/// machine has ([`mt_net::parse_address`]); anything else fails the primitive.
fn address_of(heap: &Heap, oop: Oop) -> Result<IpAddr, HostError> {
    let text = CliHost::text_of(heap, oop)?;
    mt_net::parse_address(&text).map_err(HostError::Io)
}

fn millis(oop: Oop) -> Result<u64, HostError> {
    u64::try_from(integer(oop)?).map_err(|_| HostError::Unsupported)
}

fn timeout(heap: &Heap, oop: Oop) -> Result<Option<Duration>, HostError> {
    if oop == heap.nil() {
        return Ok(None);
    }
    Ok(Some(Duration::from_millis(millis(oop)?)))
}

/// The bytes of a byte-object argument, read directly: the primitive has authorized the read
/// under the calling process's authority (`mt_interp::Host`, ADR-002).
fn bytes_of(heap: &Heap, oop: Oop) -> Result<Vec<u8>, HostError> {
    if oop.is_reference() && heap.format(oop) == Format::Bytes {
        // A `basicResize:`d buffer's bytes up to its logical size (RV-PF6's finding 3; D205).
        Ok(heap.logical_bytes(oop).to_vec())
    } else {
        Err(HostError::Unsupported)
    }
}

/// Lowercase hexadecimal digits of `bytes`.
fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `nil`, or an Array of Strings: the paths `sourcesDiverged` is asked about. The primitive has
/// authorized the read of the Array and of each text, or has handed copies over.
fn optional_paths(heap: &Heap, oop: Oop) -> Result<Option<Vec<String>>, HostError> {
    if oop == heap.nil() {
        return Ok(None);
    }
    if !oop.is_reference() || heap.format(oop) != Format::Pointers {
        return Err(HostError::Unsupported);
    }
    // The Array's logical size (`basicResize:`; RV-PF6's re-check).
    (0..heap.logical_len(oop))
        .map(|i| {
            String::from_utf8(bytes_of(heap, heap.slot(oop, i))?)
                .map_err(|_| HostError::Unsupported)
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

fn small(value: u64) -> Result<Oop, HostError> {
    i64::try_from(value)
        .ok()
        .and_then(Oop::small_integer)
        .ok_or(HostError::Unsupported)
}

fn io(error: mt_net::NetError) -> HostError {
    HostError::Io(error.to_string())
}

/// `path` (relative to `root`, or absolute) resolved to a canonical file inside the canonical
/// `root`; anything else, including a file that does not exist, is refused with a message that
/// names no path.
fn resolve_under(root: &Path, path: &Path) -> Result<PathBuf, HostError> {
    let refused = || HostError::Io("the file is outside the granted directory".to_string());
    let root = root.canonicalize().map_err(|_| refused())?;
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let file = candidate.canonicalize().map_err(|_| refused())?;
    if file.starts_with(&root) && file != root {
        Ok(file)
    } else {
        Err(refused())
    }
}

/// The class-side declarations of a `classDefine` or `classUpdate` argument read with the
/// Tonel reader's grammar (`mt_boot::runtime_declaration`, ADR-021 F.1): the primitive passes
/// each as a name, a form and a rule's text; the reader accepts and refuses what a header may
/// declare.
fn runtime_declarations(list: &[ClassSideBinding]) -> Result<Vec<RuntimeDeclaration>, String> {
    list.iter()
        .map(|d| runtime_declaration(d.form.marker(), &d.name, d.rule.as_deref()))
        .collect()
}

impl Host for CliHost {
    fn caller(&mut self, caller: HostCaller) {
        self.caller = Some(caller);
    }

    fn admits(&self, op: &str, pid: u64) -> bool {
        match op {
            "stdioReadLine" | "stdioWriteLine" => {
                *self.settings.channel_owner.borrow() == Some(pid)
            }
            _ => true,
        }
    }

    fn transcript_write(&mut self, bytes: &[u8]) {
        if !self.settings.discard_transcript.get() {
            self.reports
                .transcript
                .borrow_mut()
                .extend_from_slice(bytes);
        }
        // ADR-035 C.3 (slice WS-MC1b): under `manytalk mcp` the Transcript goes to standard
        // error, never to standard output, which carries the endpoint's messages alone.
        if self.settings.transcript_to_stderr.get() {
            // Through `crate::output`'s diverted standard error (the review's m2): never waits.
            let text = String::from_utf8_lossy(&line_feeds(bytes)).into_owned();
            err!("{text}");
        }
        if self.echo {
            // Smalltalk's `Character cr` is a bare carriage return; the terminal gets a line
            // feed for it (a CR LF pair stays as it is).
            let mut text = line_feeds(bytes);
            // ADR-024 B.9: a Windows console refuses bytes that are not UTF-8 — the standard
            // library answers an error, which would drop the text —, so on a console they become
            // U+FFFD there; a pipe or a file keeps the bytes as they are.
            if cfg!(windows) {
                use std::io::IsTerminal;
                if std::str::from_utf8(&text).is_err() && std::io::stdout().is_terminal() {
                    text = String::from_utf8_lossy(&text).into_owned().into_bytes();
                }
            }
            // A reader of standard output that went away ends the command quietly (slice WS-K7,
            // `crate::output`), as the result's line would; any other failure is ignored, as
            // before.
            let mut out = std::io::stdout().lock();
            let written = out.write_all(&text).and_then(|()| out.flush());
            if let Some(last) = text.last() {
                self.settings.line_open.set(*last != b'\n');
            }
            drop(out);
            let _ = crate::output::ending_on_broken_pipe(written);
        }
    }

    fn transcript_flush(&mut self) {
        if self.echo {
            let _ = crate::output::ending_on_broken_pipe(std::io::stdout().flush());
        }
    }

    fn report_unhandled(&mut self, report: &str) {
        self.reports.reported.set(true);
        *self.reports.last.borrow_mut() = Some(report.to_string());
        if self.reports.quiet.get() {
            return;
        }
        // ADR-021 D.5: under `manytalk serve` the report waits for the `Transcript` service, to
        // which the command hands it between two slices (the host has no heap here and runs
        // inside a worker's step); `run` and `test` keep standard error.
        if self.settings.report_to_transcript.get() {
            self.reports.pending.borrow_mut().push(report);
        } else {
            errln!("{report}");
        }
    }

    fn compile_and_install(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        source: &str,
        request: CompileRequest,
    ) -> Result<Oop, HostError> {
        let class = request.class.is_reference().then_some(request.class);
        compile_doit_into_image(
            heap,
            roots,
            &self.values,
            source,
            request.receiver,
            class,
            &self.primitive_effects,
            true,
        )
        .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn compile_method(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        source: &str,
        class: Oop,
        category: Option<&str>,
    ) -> Result<Oop, HostError> {
        compile_method_into_image(
            heap,
            roots,
            &self.values,
            source,
            class,
            category,
            &self.primitive_effects,
            true,
        )
        .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn assemble_method(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        method: &mt_bytecode::CompiledMethod,
        class: Oop,
        source: Option<&str>,
        category: Option<&str>,
        after: mt_core::reshape::ClassAfter<'_>,
    ) -> Result<Oop, HostError> {
        let values = &self.values;
        assemble_method_into_image(heap, roots, values, method, class, source, category, after)
            .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn compile_warnings(
        &mut self,
        heap: &Heap,
        source: &str,
        request: CompileRequest,
    ) -> Result<Vec<String>, HostError> {
        let class = request.class.is_reference().then_some(request.class);
        doit_warnings_in_image(heap, source, request.receiver, class)
            .map(|warnings| warnings.iter().map(ToString::to_string).collect())
            .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn define_value_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        name: Oop,
        superclass: Oop,
        fields: Oop,
        equality_key: Oop,
        constraints: Oop,
        export_projection: Oop,
    ) -> Result<Oop, HostError> {
        let nil = heap.nil();
        // `valueClassDeclare` has authorized the read of this argument graph, six steps deep,
        // under the calling process's authority (`mt_interp::Host`, ADR-002).
        let elements = |oop: Oop| -> Result<Vec<Oop>, HostError> {
            if oop.is_reference() && heap.format(oop) == Format::Pointers {
                // The logical size (`basicResize:`; RV-PF6's re-check).
                Ok((0..heap.logical_len(oop))
                    .map(|i| heap.slot(oop, i))
                    .collect())
            } else {
                Err(HostError::Unsupported)
            }
        };
        // Pairs: nil, a corpus Dictionary (a HashedCollection whose `array` holds Associations
        // and nils), or a sequence of Associations or 2-slot `(key, value)` pairs.
        let pairs_of = |oop: Oop| -> Result<Vec<(Oop, Oop)>, HostError> {
            if oop == nil {
                return Ok(Vec::new());
            }
            let entries = match hashed_collection_array(heap, oop) {
                Some(array) => elements(array)?
                    .into_iter()
                    .filter(|e| *e != nil && e.is_reference())
                    .collect(),
                None => elements(oop)?,
            };
            entries
                .into_iter()
                .map(|pair| {
                    let slots = elements(pair)?;
                    match slots.as_slice() {
                        [key, value] => Ok((*key, *value)),
                        _ => Err(HostError::Unsupported),
                    }
                })
                .collect()
        };
        let fields = elements(fields)?;
        let key = if equality_key == nil {
            None
        } else {
            Some(elements(equality_key)?)
        };
        let pairs = pairs_of(constraints)?;
        // ADR-016 §3: `{ #fields -> { #f -> #kind ... }. #limits -> { #depth -> 4 ... } }`.
        let projection = if export_projection == nil {
            None
        } else {
            let view = ImageView::new(heap).map_err(|_| HostError::Unsupported)?;
            let mut projection = mt_boot::LiveProjection::default();
            for (entry, value) in pairs_of(export_projection)? {
                match view.text(entry).as_deref() {
                    Some("fields") => projection.fields = pairs_of(value)?,
                    Some("limits") => {
                        projection.limits = pairs_of(value)?
                            .into_iter()
                            .map(|(limit, value)| Ok((limit, integer(value)?)))
                            .collect::<Result<_, HostError>>()?;
                    }
                    other => projection.unknown.push(other.unwrap_or("?").to_string()),
                }
            }
            Some(projection)
        };
        define_value_class(
            heap,
            roots,
            &self.values,
            name,
            superclass,
            &fields,
            key.as_deref(),
            &pairs,
            projection.as_ref(),
        )
        .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn define_class(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        spec: &ClassDefinitionSpec,
    ) -> Result<Oop, HostError> {
        let declarations = |list: &[ClassSideBinding], key: &str| {
            runtime_declarations(list).map_err(|e| {
                HostError::Compilation(format!("invalid class definition: {key}: {e}"))
            })
        };
        let escape_schema = match &spec.escape_schema {
            None => None,
            Some(schema) => {
                let causal_limit = match schema.causal_limit {
                    None => None,
                    Some(limit) => Some(u32::try_from(limit).map_err(|_| {
                        HostError::Compilation(format!(
                            "invalid class definition: the causal limit {limit} is out of range"
                        ))
                    })?),
                };
                Some(EscapeSchema {
                    tag: schema.tag.clone(),
                    delivery: schema.delivery.clone(),
                    fields: schema.fields.clone(),
                    omitting: schema
                        .omitting
                        .iter()
                        .map(|(field, default)| {
                            let default = match default {
                                SchemaDefault::Nil => StonValue::Nil,
                                SchemaDefault::Boolean(true) => StonValue::True,
                                SchemaDefault::Boolean(false) => StonValue::False,
                                SchemaDefault::Integer(value) => StonValue::Integer(*value),
                                SchemaDefault::Text(text) => StonValue::String(text.clone()),
                                SchemaDefault::Symbol(text) => StonValue::Symbol(text.clone()),
                            };
                            (field.clone(), default)
                        })
                        .collect(),
                    causal_limit,
                    resumption: schema.resumption.clone(),
                    summary: schema.summary.clone(),
                    extra: Vec::new(),
                })
            }
        };
        let export_projection = spec
            .export_projection
            .as_ref()
            .map(|p| ExportProjectionDecl {
                fields: p.fields.clone(),
                limits: p.limits.clone(),
                extra: p
                    .unknown
                    .iter()
                    .map(|key| (key.clone(), StonValue::Nil))
                    .collect(),
            });
        let spec = RuntimeClassSpec {
            name: spec.name.clone(),
            superclass: spec.superclass,
            kind: match spec.kind {
                DefinedKind::Identity => ClassKind::Identity,
                DefinedKind::Value => ClassKind::Value,
                DefinedKind::Abstract => ClassKind::Abstract,
            },
            shape: match spec.shape {
                DefinedShape::Pointers => InstanceShape::Normal,
                DefinedShape::Variable => InstanceShape::Variable,
                DefinedShape::Bytes => InstanceShape::Bytes,
                DefinedShape::Words => InstanceShape::Words,
                DefinedShape::Weak => InstanceShape::Weak,
                DefinedShape::Ephemeron => InstanceShape::Ephemeron,
            },
            instance_variables: spec.instance_variables.clone(),
            equality_key: spec.equality_key.clone(),
            constraints: spec.constraints.clone(),
            class_variables: declarations(&spec.class_variables, "classVars")?,
            class_instance_variables: declarations(
                &spec.class_instance_variables,
                "classInstVars",
            )?,
            category: spec.category.clone(),
            package: spec.package.clone(),
            comment: spec.comment.clone(),
            escape_schema,
            export_projection,
            seal: false,
        };
        define_class(heap, roots, &self.values, &spec)
            .map_err(|e| HostError::Compilation(e.to_string()))
    }

    fn update_declared_bindings(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        class: Oop,
        additions: &[ClassSideBinding],
    ) -> Result<DeclaredBindingsUpdate, HostError> {
        let additions = runtime_declarations(additions)
            .map_err(|e| HostError::Compilation(format!("invalid class update: classVars: {e}")))?;
        let updated = update_declared_bindings(heap, roots, &self.values, class, &additions)
            .map_err(|e| {
                HostError::Compilation(match e {
                    mt_boot::LiveError::Invalid(problem) => {
                        format!("invalid class update: {problem}")
                    }
                    other => other.to_string(),
                })
            })?;
        Ok(DeclaredBindingsUpdate {
            method: updated.method,
            bindings: updated.bindings,
        })
    }

    fn net_operation(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        op: &str,
        args: &[Oop],
    ) -> Result<Oop, HostError> {
        let arg = |i: usize| args.get(i).copied().ok_or(HostError::Unsupported);
        let nil = heap.nil();
        match op {
            "netListen" => {
                let port = |oop| u16::try_from(integer(oop)?).map_err(|_| HostError::Unsupported);
                // Beyond loopback the pool binds what was granted alone (T70).
                let addr = match args {
                    [_, number] => loopback(port(*number)?),
                    [_, address, number] => {
                        SocketAddr::new(address_of(heap, *address)?, port(*number)?)
                    }
                    _ => return Err(HostError::Unsupported),
                };
                let (listener, _) = self.net().listen(addr).map_err(io)?;
                // The caller that bound the listener holds it (slice WS-MV3b).
                self.settings
                    .net_owners
                    .borrow()
                    .hold(listener, self.caller);
                small(listener.0)
            }
            // Nobody has to hold them: a port is no secret, and no handle is given out.
            "netLocalPort" if arg(1)? == nil => {
                let mut bytes = Vec::new();
                for (local, since) in self.net().pool().listeners() {
                    bytes.extend(local.port().to_be_bytes());
                    bytes.extend(since.to_be_bytes());
                }
                self.byte_array(heap, roots, &bytes)
            }
            "netLocalPort" => {
                let port = self.net().local_port(self.held(arg(1)?)?).map_err(io)?;
                small(u64::from(port))
            }
            "netAccept" => {
                let timeout = timeout(heap, arg(2)?)?;
                match self
                    .net()
                    .accept(self.held(arg(1)?)?, timeout)
                    .map_err(io)?
                {
                    Some((connection, _peer)) => {
                        self.settings
                            .net_owners
                            .borrow()
                            .hold(connection, self.caller);
                        small(connection.0)
                    }
                    None => Ok(nil),
                }
            }
            // ADR-T01 F row H4: a process outside the scheduler connects synchronously, under
            // the same grant (T32).
            "netConnect" => {
                let (addr, timeout) = self.connect_arguments(heap, args)?;
                match self.net().connect(addr, timeout).map_err(io)? {
                    Some(connection) => {
                        self.settings
                            .net_owners
                            .borrow()
                            .hold(connection, self.caller);
                        small(connection.0)
                    }
                    None => Ok(nil),
                }
            }
            "netRead" => {
                let max = usize::try_from(integer(arg(2)?)?).map_err(|_| HostError::Unsupported)?;
                let timeout = timeout(heap, arg(3)?)?;
                match self
                    .net()
                    .read(self.held(arg(1)?)?, max, timeout)
                    .map_err(io)?
                {
                    Some(bytes) => self.byte_array(heap, roots, &bytes),
                    None => Ok(nil),
                }
            }
            "netWrite" => {
                let bytes = bytes_of(heap, arg(2)?)?;
                let timeout = timeout(heap, arg(3)?)?;
                let sent = self
                    .net()
                    .write(self.held(arg(1)?)?, &bytes, timeout)
                    .map_err(io)?;
                small(sent as u64)
            }
            "netShutdown" => {
                self.net().shutdown(self.held(arg(1)?)?).map_err(io)?;
                Ok(nil)
            }
            "netClose" => {
                let handle = self.held(arg(1)?)?;
                let closed = self.net().close(handle);
                // Also when the pool closed the connection before, at its pending deadline
                // (ADR-T01 F row H7): the handle is gone either way.
                self.settings.net_owners.borrow().forget(handle);
                closed.map_err(io)?;
                Ok(nil)
            }
            // Slice WS-MV3b (its review's M1): a handle passed on as a capability. The holder
            // asks for a fresh key; the caller that presents it holds the handle from then on.
            "netHandOver" => {
                let handle = self.held(arg(1)?)?;
                let key = hex_of(&self.net().entropy(16).map_err(io)?);
                self.settings
                    .net_owners
                    .borrow()
                    .offer(handle, key.clone().into_bytes());
                self.byte_array(heap, roots, key.as_bytes())
            }
            "netClaim" => {
                let handle = handle(arg(1)?)?;
                let key = bytes_of(heap, arg(2)?)?;
                if self
                    .settings
                    .net_owners
                    .borrow()
                    .claim(handle, &key, self.caller)
                {
                    Ok(nil)
                } else {
                    Err(HostError::Io(
                        "the key does not hand this socket handle over".to_string(),
                    ))
                }
            }
            // ADR-T01 F row H18. A limit that was read is kept: on macOS it takes a shell, and no
            // part of this program changes it. That none was read is not: it takes a descriptor to
            // read it, and there may have been none. One beyond a SmallInteger bounds nothing.
            "netDescriptorLimit" => {
                static LIMIT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
                let limit = LIMIT.get().copied().or_else(|| {
                    let read = mt_platform::descriptor_limit()?;
                    Some(*LIMIT.get_or_init(|| read))
                });
                Ok(limit.and_then(|limit| small(limit).ok()).unwrap_or(nil))
            }
            "clockMonotonicMillis" => small(self.net().monotonic_millis().map_err(io)?),
            // ADR-T01 F row H13 (T43, T46): the clock that counts through
            // sleep, from the machine's boot; none on the platform fails the primitive.
            "clockContinuousMicros" => small(self.net().continuous_micros().map_err(io)?),
            "clockWallMillis" => small(self.net().wall_millis().map_err(io)?),
            "clockSleepMillis" => {
                let duration = Duration::from_millis(millis(arg(1)?)?);
                self.net().sleep(duration).map_err(io)?;
                Ok(nil)
            }
            "entropyBytes" => {
                let count =
                    usize::try_from(integer(arg(1)?)?).map_err(|_| HostError::Unsupported)?;
                let bytes = self.net().entropy(count).map_err(io)?;
                self.byte_array(heap, roots, &bytes)
            }
            "fileRead" => {
                let path = String::from_utf8(bytes_of(heap, arg(1)?)?)
                    .map_err(|_| HostError::Unsupported)?;
                let file = self.settings.readable_file(&path)?;
                let bytes = self.net().read_file(&file).map_err(io)?;
                self.byte_array(heap, roots, &bytes)
            }
            "fileWrite" => {
                let path = String::from_utf8(bytes_of(heap, arg(1)?)?)
                    .map_err(|_| HostError::Unsupported)?;
                let file = self.settings.writable_file(&path)?;
                let bytes = bytes_of(heap, arg(2)?)?;
                // ADR-035 K.7 (slice WS-MV5): under a sources root's bases the host writes the file
                // itself, compared with its base before the write and again right before the
                // rename (`crate::sources::Sources::write_checked`); a submitted write comes here.
                let sources = self.settings.sources.borrow().clone();
                // ADR-035 J.7 (slice WS-RJ1): a write into the sources root is followed.
                let journal = self.settings.journal.borrow().clone();
                let token = journal.as_ref().map(|journal| {
                    let token = journal.write_token();
                    journal.write_starting(token, &file, &bytes);
                    token
                });
                let written = match &sources {
                    Some(sources) => sources.write_checked(&file, &bytes).map_err(HostError::Io),
                    None => self.net().write_file(&file, &bytes).map_err(io),
                };
                if let (Some(journal), Some(token)) = (&journal, token) {
                    journal.write_ended(token, written.is_ok());
                }
                small(written? as u64)
            }
            // ADR-T01 F row H5: the data directory's seven, for a process outside the scheduler
            // (a submitted one comes through `operation`).
            "dataAppend" | "dataRead" | "dataSize" | "dataList" | "dataDelete" | "dataReplace"
            | "dataTruncate" => {
                let Operation::Data(operation) = self.data_operation(heap, op, args)? else {
                    return Err(HostError::Unsupported);
                };
                let outcome = self.net().data(operation).map_err(io)?;
                self.answer(heap, roots, outcome)
            }
            // ADR-T01 F row H8: the trust suite's nine, likewise.
            op if crate::trust::is_operation(op) => {
                let operation = self.trust_operation(heap, op, args)?;
                let outcome = self.net().hosted(operation).map_err(io)?;
                self.answer(heap, roots, outcome)
            }
            // ADR-T01 F rows H7 and H8, slice tessera-carrier, and row H4's amendment, likewise.
            op if CARRIER_OPERATIONS.contains(&op) || op == "netConnectBegin" => {
                let operation = self.operation(heap, op, args)?;
                let outcome = self.net().carried(operation).map_err(io)?;
                self.answer(heap, roots, outcome)
            }
            // ADR-035 J.3, J.4, J.7 (slice WS-RJ1): the change journal's primitives, served by
            // `crate::journal` under `manytalk mcp --project` and `serve --project --mcp`.
            "fileAppend" => {
                let path = Self::text_of(heap, arg(1)?)?;
                let bytes = bytes_of(heap, arg(2)?)?;
                let sync = integer(arg(3)?)? != 0;
                let size = self
                    .journal()?
                    .append(&path, &bytes, sync)
                    .map_err(HostError::Io)?;
                small(size)
            }
            // A unit's snapshot and the rewind's comparison are the host's work, which a
            // supervised child's watchdog does not take for a stuck slice (slice WS-RJ2).
            "sourcesSnapshot" => {
                let unit = u64::try_from(integer(arg(1)?)?).map_err(|_| HostError::Unsupported)?;
                let journal = self.journal()?;
                let answer = crate::supervisor::host_work(|| journal.snapshot(unit))
                    .map_err(HostError::Io)?;
                self.byte_array(heap, roots, answer.as_bytes())
            }
            "sourcesCompare" => {
                let journal = self.journal()?;
                // The walk of the same call's poll; without an argument, or nil, the host walks anew.
                let number = match args.get(1) {
                    Some(walk) if *walk != nil => {
                        Some(u64::try_from(integer(*walk)?).map_err(|_| HostError::Unsupported)?)
                    }
                    _ => None,
                };
                let answer = crate::supervisor::host_work(|| journal.compare(number))
                    .map_err(HostError::Io)?;
                self.byte_array(heap, roots, answer.as_bytes())
            }
            "sourcesWritten" => {
                let path = Self::text_of(heap, arg(1)?)?;
                match self.journal()?.written(&path) {
                    Some(hash) => self.byte_array(heap, roots, hash.as_bytes()),
                    None => Ok(nil),
                }
            }
            "journalRecovery" => match self.settings.journal.borrow().clone() {
                Some(journal) => {
                    let record = journal.recovery();
                    // ADR-035 K.7 (slice WS-MV10): the image starts the journal a take-over
                    // opened; from now on its tools may write, which the poll's answer says.
                    if let Some(sources) = self.settings.sources.borrow().as_ref() {
                        sources.journal_started();
                    }
                    self.byte_array(heap, roots, record.as_bytes())
                }
                None => Ok(nil),
            },
            "journalEntry" => {
                let seq = u64::try_from(integer(arg(1)?)?).map_err(|_| HostError::Unsupported)?;
                match self.journal()?.entry(seq).map_err(HostError::Io)? {
                    Some(text) => self.byte_array(heap, roots, text.as_bytes()),
                    None => Ok(nil),
                }
            }
            // ADR-035 K.8 (slice WS-MV5): the poll's host half and the image's taking a file in,
            // under every sources root.
            "sourcesDiverged" => {
                let paths = optional_paths(heap, arg(1)?)?;
                let texts = integer(arg(2)?)? != 0;
                // The poll of the sources root is the host's work, which a supervised child's
                // watchdog does not take for a stuck slice (the batch's seam with WS-RJ2, m7).
                let sources = self.sources()?;
                let journal = self.settings.journal.borrow().clone();
                let writes = journal.as_ref().map(|journal| journal.writes());
                let (answer, walk) =
                    crate::supervisor::host_work(|| sources.diverged(paths.as_deref(), texts))
                        .map_err(HostError::Io)?;
                if let (Some(journal), Some(writes), Some(walk)) = (journal, writes, walk) {
                    journal.leave(walk, writes);
                }
                self.byte_array(heap, roots, answer.as_bytes())
            }
            "sourcesRebase" => {
                let path = Self::text_of(heap, arg(1)?)?;
                let hash = Self::text_of(heap, arg(2)?)?;
                let adopted = integer(arg(3)?)? != 0;
                let taken = self
                    .sources()?
                    .rebase(&path, &hash)
                    .map_err(HostError::Io)?;
                // A file the image took in, or that says what the image has in another form, is what
                // the rewind's detection expects too (J.7).
                if taken
                    && adopted
                    && let Some(journal) = self.settings.journal.borrow().as_ref()
                {
                    journal.rebase(&path, &hash);
                }
                small(u64::from(taken))
            }
            // ADR-035 C.3 (slice WS-MC1b): `manytalk mcp`'s line channel, refused elsewhere.
            "stdioReadLine" => match self.channel()?.input.take() {
                crate::channel::Line::Text(bytes) => self.byte_array(heap, roots, &bytes),
                // A line too long, dropped: its length, which no line's answer is.
                crate::channel::Line::TooLong(length) => small(length as u64),
                crate::channel::Line::Waiting => Ok(nil),
                crate::channel::Line::End => self.byte_array(heap, roots, &[]),
            },
            "stdioWriteLine" => {
                // Not a message: how many of the lines that it took the image has not done yet.
                if let Some(count) = arg(1)?.small_integer_value() {
                    let haste = self
                        .channel()?
                        .input
                        .owes(usize::try_from(count).unwrap_or(0));
                    return small(haste as u64);
                }
                let message = bytes_of(heap, arg(1)?)?;
                self.channel()?
                    .output
                    .write_line(&message)
                    .map_err(|refused| HostError::Io(format!("stdioWriteLine: {refused:?}")))?;
                Ok(nil)
            }
            _ => Err(HostError::Unsupported),
        }
    }

    fn trust_verify(
        &self,
        kind: u8,
        public_key: &[u8],
        context: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> Option<bool> {
        let scheme = crate::trust::scheme(kind)?;
        mt_trust::verify(scheme, public_key, context, message, signature).ok()
    }

    fn submit(
        &mut self,
        heap: &mut Heap,
        _roots: &mut dyn Roots,
        op: &str,
        args: &[Oop],
    ) -> Result<ServiceId, HostError> {
        let operation = self.operation(heap, op, args)?;
        // ADR-035 K.7 (slice WS-MV5; the review's m1): under a sources root's bases a write is the
        // host's own, compared again right before its rename, which the pool's write cannot be:
        // the primitive falls back to the synchronous path (`net_operation`'s `fileWrite`).
        if matches!(operation, Operation::WriteFile { .. })
            && self.settings.sources.borrow().is_some()
        {
            return Err(HostError::Unsupported);
        }
        // ADR-035 J.7 (slice WS-RJ1): a write into the sources root is noted before it starts,
        // so that a comparison meanwhile takes its new contents for the image's.
        let journal = self.settings.journal.borrow().clone();
        let token = match (&journal, &operation) {
            (Some(journal), Operation::WriteFile { path, bytes }) => {
                let token = journal.write_token();
                journal.write_starting(token, path, bytes);
                Some(token)
            }
            _ => None,
        };
        let submitted = self.net().pool().submit(operation);
        if let (Some(journal), Some(token)) = (&journal, token) {
            match &submitted {
                Ok(id) => journal.write_submitted(token, id.0),
                Err(_) => journal.write_ended(token, false),
            }
        }
        let id = submitted.map_err(io)?;
        Ok(ServiceId(id.0))
    }

    fn completion(
        &mut self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        id: ServiceId,
    ) -> Option<Result<Oop, HostError>> {
        let completion = self.net().pool().completions().take(OperationId(id.0))?;
        if let Some(journal) = self.settings.journal.borrow().as_ref() {
            journal.operation_ended(id.0, completion.result.is_ok());
        }
        Some(match completion.result {
            Ok(outcome) => self.answer(heap, roots, outcome),
            Err(error) => Err(io(error)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_socket_handle_is_its_holders_and_passes_on_by_its_key() {
        // Slice WS-MV3b, its review's M1: the caller that opened or accepted a handle holds it;
        // another caller is refused, a handle never seen is its first caller's, a claim with the
        // key its holder handed out moves it and spends the key, a wrong key moves nothing.
        let mut owners = NetOwners::default();
        let listener = HostCaller::Actor(7);
        let task = HostCaller::Process(41);
        let evaluation = HostCaller::Process(99);
        owners.hold(Handle(1), Some(listener));
        assert!(owners.admits(Handle(1), Some(listener)));
        assert!(!owners.admits(Handle(1), Some(evaluation)));
        assert!(owners.admits(Handle(5), Some(task)), "a handle never seen");
        assert!(!owners.admits(Handle(5), Some(evaluation)));
        assert!(owners.admits(Handle(1), None), "the host's own call");
        assert!(
            owners.admits(Handle((1 << 32) + 1), Some(evaluation)),
            "another handle, whatever its last 32 bits are"
        );
        owners.offer(Handle(1), b"00112233445566778899aabbccddeeff".to_vec());
        assert!(!owners.claim(
            Handle(1),
            b"00112233445566778899aabbccddeefe",
            Some(evaluation)
        ));
        assert!(!owners.claim(Handle(1), b"short", Some(evaluation)));
        assert!(owners.admits(Handle(1), Some(listener)));
        assert!(owners.claim(Handle(1), b"00112233445566778899aabbccddeeff", Some(task)));
        assert!(owners.admits(Handle(1), Some(task)));
        assert!(!owners.admits(Handle(1), Some(listener)));
        assert!(
            !owners.claim(
                Handle(1),
                b"00112233445566778899aabbccddeeff",
                Some(evaluation)
            ),
            "spent"
        );
        owners.forget(Handle(1));
        assert!(
            owners.admits(Handle(1), Some(evaluation)),
            "closed: the pool refuses it then"
        );
    }

    #[test]
    fn argument_conversions() {
        assert_eq!(integer(Oop::small_integer(5).unwrap()), Ok(5));
        assert_eq!(integer(Oop::NULL), Err(HostError::Unsupported));
        assert_eq!(handle(Oop::small_integer(7).unwrap()), Ok(Handle(7)));
        let large = Oop::small_integer((1 << 32) + 7).unwrap();
        assert_eq!(handle(large), Ok(Handle((1 << 32) + 7)));
        assert_eq!(
            handle(Oop::small_integer(-1).unwrap()),
            Err(HostError::Unsupported)
        );
        assert_eq!(millis(Oop::small_integer(250).unwrap()), Ok(250));
        // ADR-T01 F row H4: `netConnect`'s port, 1 to 65535, on loopback alone.
        assert_eq!(connect_port(Oop::small_integer(1).unwrap()), Ok(1));
        assert_eq!(connect_port(Oop::small_integer(65535).unwrap()), Ok(65535));
        for refused in [0, -1, 65536] {
            assert_eq!(
                connect_port(Oop::small_integer(refused).unwrap()),
                Err(HostError::Unsupported),
                "{refused}"
            );
        }
        assert!(loopback(8765).ip().is_loopback());
        assert_eq!(small(42).unwrap().small_integer_value(), Some(42));
        assert_eq!(small(u64::MAX), Err(HostError::Unsupported));
    }

    #[test]
    fn a_connect_reaches_its_own_listeners_and_granted_ports_alone() {
        // TESSERA's decision T32: before any attempt, a port of an open listener of
        // the process's pool, or a port granted when it started (`run --connect`); any other —
        // another program's listener, a port nothing listens on, an own listener closed since —
        // is refused with the rule's error, never `nil`.
        let patient = Some(Duration::from_secs(5));
        let net = SyncNet::new(2);
        let refused = Err(HostError::Io(CONNECT_NOT_GRANTED.to_string()));
        // Another program's listener on loopback, and a port nothing listens on.
        let outside = std::net::TcpListener::bind(loopback(0)).unwrap();
        let outside_port = outside.local_addr().unwrap().port();
        let closed_port = std::net::TcpListener::bind(loopback(0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_eq!(connectable(loopback(outside_port), net.pool()), refused);
        assert_eq!(connectable(loopback(closed_port), net.pool()), refused);
        // An own listener, without a grant.
        let (listener, own_port) = net.listen_loopback(0).unwrap();
        assert_eq!(
            connectable(loopback(own_port), net.pool()),
            Ok(loopback(own_port))
        );
        let client = net.connect(loopback(own_port), patient).unwrap();
        assert!(client.is_some(), "an own listener is reached");
        net.close(client.unwrap()).unwrap();
        // Closed since: refused, unless granted.
        net.close(listener).unwrap();
        assert_eq!(connectable(loopback(own_port), net.pool()), refused);
        // Granted ports: reached; one nothing listens on answers `nil`, as before T32.
        net.pool().grant(Reach {
            connect: [loopback(outside_port), loopback(closed_port)].into(),
            ..Reach::default()
        });
        let addr = connectable(loopback(outside_port), net.pool()).unwrap();
        assert_eq!(addr, loopback(outside_port));
        let granted = net.connect(addr, patient).unwrap();
        assert!(granted.is_some(), "a granted port is reached");
        assert!(outside.accept().is_ok());
        net.close(granted.unwrap()).unwrap();
        let addr = connectable(loopback(closed_port), net.pool()).unwrap();
        assert_eq!(net.connect(addr, patient).unwrap(), None);
        // A grant names an address and a port: the same port at another address is refused.
        let elsewhere = SocketAddr::new("192.0.2.7".parse().unwrap(), closed_port);
        assert_eq!(connectable(elsewhere, net.pool()), refused);
        // An own listener admits a connect on loopback alone (T70): the same listener, its address
        // held to what holds beyond loopback, is told apart by the pool, which asks for a grant.
        let (_listener, own_port) = net.listen_loopback(0).unwrap();
        net.pool().expose(loopback(0).ip());
        let addr = connectable(loopback(own_port), net.pool()).unwrap();
        assert_eq!(
            net.connect(addr, patient).unwrap_err().kind,
            mt_net::NetErrorKind::RemoteBindingRefused
        );
    }

    #[test]
    fn synchronous_operations_leave_no_early_completion_in_the_scheduler() {
        // ADR-011 notes "WS-K5" (owner question 1) and "WS-K6"; §27.1. The session's pool tells
        // the scheduler of the completions processes park on, and of no other. A synchronous
        // external's completion used to reach `service_completed` too, where no registration
        // ever claimed it: its id stayed among the early completions for the session's lifetime,
        // three per connection that `manytalk serve` served.
        const ROUNDS: usize = 50;
        const SUBMITTED: usize = 8;
        let patient = Some(Duration::from_secs(5));
        let sched = Arc::new(Scheduler::new(mt_sched::Mode::Reference { seed: 1 }));
        let pool = NetPool::default();
        let net = pool.get(&sched);
        for _ in 0..ROUNDS {
            // `net_operation` over one connection: `netListen`, `netLocalPort`, the accept and
            // the connect (ADR-T01 F row H4) of a process outside the scheduler (`host_service`'s
            // fallback), `netShutdown`, `netClose`, the clocks and `entropyBytes`.
            let (listener, port) = net.listen_loopback(0).unwrap();
            assert_eq!(net.local_port(listener).unwrap(), port);
            let client = net.connect(loopback(port), patient).unwrap().unwrap();
            let (connection, _) = net.accept(listener, patient).unwrap().unwrap();
            net.shutdown(connection).unwrap();
            net.close(connection).unwrap();
            net.close(listener).unwrap();
            net.monotonic_millis().unwrap();
            net.continuous_micros().unwrap();
            net.wall_millis().unwrap();
            net.entropy(16).unwrap();
            net.close(client).unwrap();
        }
        // Operations submitted as `submit` submits them, not yet registered: the pool's waker
        // still hands each completion to the scheduler.
        let ids: Vec<OperationId> = (0..SUBMITTED)
            .map(|_| net.pool().submit(Operation::MonotonicMillis).unwrap())
            .collect();
        for id in &ids {
            assert!(net.pool().completions().wait_for(*id, patient).is_some());
        }
        // Joining the pool's threads: every waker call they were to make is made.
        net.pool().shutdown();
        assert_eq!(
            sched.early_completions(),
            SUBMITTED,
            "only the submitted operations' completions reach the scheduler"
        );
        // The registrations that follow their submissions claim them all.
        for id in ids {
            sched.register_service(ServiceId(id.0), mt_core::Pid(1));
        }
        assert_eq!(sched.early_completions(), 0);
        assert_eq!(sched.pending_services(), 0);
    }

    #[test]
    fn reports_wait_for_the_transcript_bounded() {
        // ADR-021 D.5: the queue `manytalk serve` drains between two slices.
        let mut pending = PendingReports::default();
        assert_eq!(pending.take(), None);
        pending.push("Unhandled ZeroDivide: x\n  SmallInteger>>/");
        pending.push("second");
        assert_eq!(
            pending.take().as_deref(),
            Some("Unhandled ZeroDivide: x\n  SmallInteger>>/\nsecond\n")
        );
        assert_eq!(pending.take(), None);
        for i in 0..PendingReports::LIMIT + 3 {
            pending.push(&format!("report {i}"));
        }
        let text = pending.take().unwrap();
        assert_eq!(
            text.lines().filter(|l| l.starts_with("report ")).count(),
            PendingReports::LIMIT
        );
        assert!(
            text.contains("3 more unhandled-error reports were dropped"),
            "{text}"
        );
        let long = "é".repeat(PendingReports::REPORT_BYTES);
        pending.push(&long);
        let text = pending.take().unwrap();
        assert!(text.len() < PendingReports::REPORT_BYTES + 64);
        assert!(text.contains("the report is cut here"));
    }

    #[test]
    fn file_writes_go_to_the_tonel_files_of_the_sources_directory_only() {
        // ADR-021 D.6: `--sources-dir` grants writes of the Tonel files of its package
        // directories (mt_net::sources), and reads of them back; nothing without it.
        let dir = mt_scratch::path("manytalk-host-sources");
        std::fs::create_dir_all(dir.join("corpus/Pkg")).unwrap();
        std::fs::write(dir.join("corpus/Pkg/A.class.st"), b"Class { }").unwrap();
        std::fs::write(dir.join("notes.txt"), b"no").unwrap();
        let root = dir.join("corpus").canonicalize().unwrap();
        let settings = HostSettings::default();
        let class_file = root.join("Pkg/A.class.st");
        let class_text = class_file.to_str().unwrap();
        assert!(
            settings.writable_file(class_text).is_err(),
            "no grant, no write"
        );
        *settings.sources_root.borrow_mut() = Some(root.clone());
        assert_eq!(settings.writable_file(class_text).unwrap(), class_file);
        assert_eq!(
            settings.writable_file("Pkg/package.st").unwrap(),
            root.join("Pkg/package.st")
        );
        for refused in [
            dir.join("notes.txt"),
            root.join("Pkg/notes.txt"),
            root.join("../notes.txt"),
            root.join("A.class.st"),
        ] {
            assert!(
                settings.writable_file(refused.to_str().unwrap()).is_err(),
                "{refused:?}"
            );
        }
        // Reads back: an existing Tonel file of the sources root, nothing else of it.
        assert_eq!(settings.readable_file(class_text).unwrap(), class_file);
        assert!(
            settings
                .readable_file(root.join("Pkg/B.class.st").to_str().unwrap())
                .is_err()
        );
        assert!(
            settings
                .readable_file(dir.join("notes.txt").to_str().unwrap())
                .is_err()
        );
    }

    #[test]
    fn the_images_slash_joined_paths_name_files_under_the_canonical_roots() {
        // ADR-024 B.5: the corpus joins paths with `'/'` (`HttpRequestHandler`, `SourcesWriter`)
        // onto the canonical root it was given; under Windows' verbatim roots the host turns them
        // into `\` before the rules apply, so the same strings name the same files everywhere.
        let dir = mt_scratch::path("manytalk-host-joins");
        std::fs::create_dir_all(dir.join("corpus/Pkg")).unwrap();
        std::fs::create_dir_all(dir.join("web")).unwrap();
        std::fs::write(dir.join("corpus/Pkg/A.class.st"), b"Class { }").unwrap();
        std::fs::write(dir.join("web/app.js"), b"// app").unwrap();
        let sources = dir.join("corpus").canonicalize().unwrap();
        let assets = dir.join("web").canonicalize().unwrap();
        let settings = HostSettings::default();
        *settings.sources_root.borrow_mut() = Some(sources.clone());
        *settings.file_root.borrow_mut() = Some(assets.clone());
        let class_file = sources.join("Pkg").join("A.class.st");
        let joined = format!("{}/Pkg/A.class.st", sources.display());
        assert_eq!(settings.writable_file(&joined).unwrap(), class_file);
        assert_eq!(settings.readable_file(&joined).unwrap(), class_file);
        let asset = format!("{}/app.js", assets.display());
        assert_eq!(
            settings.readable_file(&asset).unwrap(),
            assets.join("app.js")
        );
    }

    #[test]
    fn a_data_directory_is_granted_by_run_and_by_test_alone() {
        // ADR-T01 F row H5: no command grants one by default; `run --data-dir` makes the directory
        // when it is missing and opens it; a file at the path is refused.
        assert!(HostSettings::default().data_root.borrow().is_none());
        let dir = mt_scratch::path("manytalk-host-data");
        let path = dir.join("node-1").join("data");
        let root = data_directory(&path).unwrap();
        std::fs::write(path.join("kept"), b"").unwrap();
        let again = data_directory(&path).unwrap();
        assert_ne!(root, again, "a grant is a handle of its own");
        assert_eq!(
            again.dir().entries().unwrap().len(),
            1,
            "an existing directory is kept"
        );
        std::fs::write(dir.join("file"), b"").unwrap();
        assert!(data_directory(&dir.join("file")).is_err());
        assert!(data_directory(&dir.join("file").join("below")).is_err());
        // TESSERA's decision T48: one holder at a time. Two handles conflict within one
        // process as across processes (`flock` on two opens, `LockFileEx` on two handles), and a
        // dropped one gives the lock back. The lock file is no name of the image's.
        let given = dir.join("node-1").join("data");
        let held = lock_data_directory(&root, &given).unwrap();
        let refused = lock_data_directory(&root, &given).unwrap_err();
        assert!(refused.contains("in use by another process"), "{refused}");
        assert!(
            refused.starts_with(&format!("--data-dir {}: ", given.display())),
            "named as given: {refused}"
        );
        assert!(path.join(DATA_LOCK_NAME).is_file());
        assert!(!mt_net::data::is_data_name(DATA_LOCK_NAME));
        drop(held);
        drop(lock_data_directory(&root, &given).expect("given back when dropped"));
        #[cfg(unix)]
        {
            std::fs::remove_file(path.join(DATA_LOCK_NAME)).unwrap();
            std::os::unix::fs::symlink(dir.join("file"), path.join(DATA_LOCK_NAME)).unwrap();
            let linked = lock_data_directory(&root, &given).unwrap_err();
            assert!(linked.contains("is not a file"), "{linked}");
        }
        let _ = std::fs::remove_dir_all(&dir);
        // `test`'s scratch directory: fresh, canonical, owner-only on Unix, distinct per guard,
        // removed with its files when the guard goes.
        let first = ScratchData::create().unwrap();
        let second = ScratchData::create().unwrap();
        assert_ne!(first.path(), second.path());
        let path = first.path().to_path_buf();
        assert!(path.is_dir() && path == path.canonicalize().unwrap());
        assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        std::fs::create_dir(path.join("log")).unwrap();
        std::fs::write(path.join("log/1"), b"record").unwrap();
        // ADR-T01 F row H8: its key directories beside it, granted with it and removed with it.
        let settings = HostSettings::default();
        assert!(settings.trust.borrow().is_none(), "no command's by default");
        first.grant(&settings);
        assert!(settings.data_root.borrow().is_some() && settings.trust.borrow().is_some());
        drop(settings);
        let made = first.paths();
        assert!(made.iter().all(|path| path.is_dir()), "{made:?}");
        drop(first);
        assert!(!path.exists(), "removed with its files");
        assert!(made.iter().all(|path| !path.exists()), "{made:?}");
        let kept = second.path().to_path_buf();
        drop(second);
        assert!(!kept.exists());
    }

    #[test]
    fn a_listing_is_a_line_per_entry_a_directory_marked() {
        // ADR-T01 F row H5: `dataList`'s answer, which `SystemData class >> list:` reads back.
        assert_eq!(data_listing(&[]), "");
        assert_eq!(
            data_listing(&[
                ("C".to_string(), false),
                ("log".to_string(), true),
                ("term".to_string(), false),
            ]),
            "C\nlog/\nterm\n"
        );
        assert!(DATA_NOT_GRANTED.contains("manytalk run --data-dir"));
    }

    #[test]
    fn file_reads_stay_inside_the_granted_directory() {
        let dir = mt_scratch::path("manytalk-host-files");
        let inside = dir.join("web");
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::write(inside.join("app.js"), b"// app").unwrap();
        std::fs::write(dir.join("secret.txt"), b"no").unwrap();
        let app = resolve_under(&inside, Path::new("app.js")).unwrap();
        assert_eq!(std::fs::read(app).unwrap(), b"// app");
        assert!(resolve_under(&inside, Path::new("../secret.txt")).is_err());
        assert!(resolve_under(&inside, &dir.join("secret.txt")).is_err());
        assert!(resolve_under(&inside, Path::new("missing.js")).is_err());
        assert!(resolve_under(&inside, Path::new("")).is_err());
        assert!(resolve_under(&dir.join("absent"), Path::new("app.js")).is_err());
    }
}
