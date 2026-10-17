//! The CLI's `mt_interp::Host`: the transcript goes to standard output (and a buffer),
//! unhandled-exception reports to standard error, `compilerEvaluate` compiles through
//! `mt_boot::live` into the running image, and the `Web-*` host primitives run on a lazily
//! created `mt_net::SyncNet`.
//!
//! # Host primitive mapping
//!
//! `net_operation` receives the primitive's name and `args[0]` = receiver, `args[1..]` =
//! arguments (`corpus/Web-Server/PRIMITIVES.md`):
//!
//! | Name | Arguments | `mt_net` operation | Answer |
//! |---|---|---|---|
//! | `netListen` | port | `listen_loopback(port)` | listener handle (SmallInteger) |
//! | `netLocalPort` | listener | `local_port` | SmallInteger |
//! | `netAccept` | listener, ms or nil | `accept(listener, timeout)` | connection handle, or `nil` on timeout |
//! | `netRead` | connection, max, ms or nil | `read(connection, max, timeout)` | `ByteArray` (empty at end of file), or `nil` on timeout |
//! | `netWrite` | connection, bytes (ByteArray or String), ms or nil | `write` | SmallInteger count sent |
//! | `netShutdown` | connection | `shutdown` | `nil` |
//! | `netClose` | handle | `close` | `nil` |
//! | `clockMonotonicMillis`, `clockWallMillis` | — | `monotonic_millis` / `wall_millis` | SmallInteger |
//! | `clockSleepMillis` | ms | `sleep` | `nil` |
//! | `entropyBytes` | count | `entropy(count)` | `ByteArray` |
//!
//! A `NetError` becomes `HostError::Io` (the primitive fails and the corpus signals
//! `NetError`); a wrong argument type `HostError::Unsupported`; an unknown name
//! `HostError::Unsupported`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

use mt_boot::{ImageView, class_index_of, compile_doit_into_image};
use mt_bytecode::EffectCategory;
use mt_core::{Branch, ClassIndex, Format, Oop, WorkerId};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_interp::{CompileRequest, Host, HostError};
use mt_net::{Handle, SyncNet};
use mt_values::Values;

/// Threads of the blocking-service pool the CLI creates on first use.
const POOL_THREADS: usize = 2;

/// Where unhandled-exception reports go: standard error, or — while `quiet` is set — only
/// the `last` report, so that an internal send (the result's `printString`) does not print a
/// report the user did not ask for. Shared between the host and the `run` command.
#[derive(Debug, Default)]
pub struct ReportSink {
    /// Whether any report was made.
    pub reported: Cell<bool>,
    /// Suppress printing; keep the report in `last`.
    pub quiet: Cell<bool>,
    /// The most recent report.
    pub last: RefCell<Option<String>>,
}

/// The CLI host.
pub struct CliHost {
    values: Rc<Values>,
    primitive_effects: BTreeMap<String, EffectCategory>,
    echo: bool,
    /// Everything written to the transcript.
    pub transcript: Vec<u8>,
    reports: Rc<ReportSink>,
    net: Option<SyncNet>,
}

impl CliHost {
    /// A host over the image's values; `echo` copies the transcript to standard output;
    /// `reports` receives unhandled-exception reports.
    pub fn new(
        values: Rc<Values>,
        primitive_effects: BTreeMap<String, EffectCategory>,
        echo: bool,
        reports: Rc<ReportSink>,
    ) -> Self {
        Self {
            values,
            primitive_effects,
            echo,
            transcript: Vec::new(),
            reports,
            net: None,
        }
    }

    fn net(&mut self) -> &SyncNet {
        self.net.get_or_insert_with(|| SyncNet::new(POOL_THREADS))
    }

    /// A completed `ByteArray` value holding `bytes`.
    fn byte_array(
        &self,
        heap: &mut Heap,
        roots: &mut dyn Roots,
        bytes: &[u8],
    ) -> Result<Oop, HostError> {
        let class = byte_array_class(heap)?;
        let oop = heap
            .alloc(
                WorkerId(0),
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

fn byte_array_class(heap: &Heap) -> Result<ClassIndex, HostError> {
    let view = ImageView::new(heap).map_err(|e| HostError::Io(e.to_string()))?;
    view.class_named("ByteArray")
        .and_then(|c| class_index_of(&view, c))
        .ok_or_else(|| HostError::Io("the image has no ByteArray class".to_string()))
}

fn integer(oop: Oop) -> Result<i64, HostError> {
    oop.small_integer_value().ok_or(HostError::Unsupported)
}

fn handle(oop: Oop) -> Result<Handle, HostError> {
    u32::try_from(integer(oop)?)
        .map(Handle)
        .map_err(|_| HostError::Unsupported)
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

fn bytes_of(heap: &Heap, oop: Oop) -> Result<Vec<u8>, HostError> {
    if oop.is_reference() && heap.format(oop) == Format::Bytes {
        Ok(heap.bytes(oop).to_vec())
    } else {
        Err(HostError::Unsupported)
    }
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

impl Host for CliHost {
    fn transcript_write(&mut self, bytes: &[u8]) {
        self.transcript.extend_from_slice(bytes);
        if self.echo {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(bytes);
            let _ = out.flush();
        }
    }

    fn transcript_flush(&mut self) {
        if self.echo {
            let _ = std::io::stdout().flush();
        }
    }

    fn report_unhandled(&mut self, report: &str) {
        self.reports.reported.set(true);
        *self.reports.last.borrow_mut() = Some(report.to_string());
        if !self.reports.quiet.get() {
            eprintln!("{report}");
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
                let port = u16::try_from(integer(arg(1)?)?).map_err(|_| HostError::Unsupported)?;
                let (listener, _) = self.net().listen_loopback(port).map_err(io)?;
                small(u64::from(listener.0))
            }
            "netLocalPort" => {
                let port = self.net().local_port(handle(arg(1)?)?).map_err(io)?;
                small(u64::from(port))
            }
            "netAccept" => {
                let timeout = timeout(heap, arg(2)?)?;
                match self.net().accept(handle(arg(1)?)?, timeout).map_err(io)? {
                    Some((connection, _peer)) => small(u64::from(connection.0)),
                    None => Ok(nil),
                }
            }
            "netRead" => {
                let max = usize::try_from(integer(arg(2)?)?).map_err(|_| HostError::Unsupported)?;
                let timeout = timeout(heap, arg(3)?)?;
                match self
                    .net()
                    .read(handle(arg(1)?)?, max, timeout)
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
                    .write(handle(arg(1)?)?, &bytes, timeout)
                    .map_err(io)?;
                small(sent as u64)
            }
            "netShutdown" => {
                self.net().shutdown(handle(arg(1)?)?).map_err(io)?;
                Ok(nil)
            }
            "netClose" => {
                self.net().close(handle(arg(1)?)?).map_err(io)?;
                Ok(nil)
            }
            "clockMonotonicMillis" => small(self.net().monotonic_millis().map_err(io)?),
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
            _ => Err(HostError::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argument_conversions() {
        assert_eq!(integer(Oop::small_integer(5).unwrap()), Ok(5));
        assert_eq!(integer(Oop::NULL), Err(HostError::Unsupported));
        assert_eq!(handle(Oop::small_integer(7).unwrap()), Ok(Handle(7)));
        assert_eq!(
            handle(Oop::small_integer(-1).unwrap()),
            Err(HostError::Unsupported)
        );
        assert_eq!(millis(Oop::small_integer(250).unwrap()), Ok(250));
        assert_eq!(small(42).unwrap().small_integer_value(), Some(42));
        assert_eq!(small(u64::MAX), Err(HostError::Unsupported));
    }
}
