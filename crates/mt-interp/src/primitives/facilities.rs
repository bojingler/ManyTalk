//! Stand-in dispatch for the facility primitives of `mt-facilities` (ADR-011 C.4) until the
//! `PrimitiveRegistry` of ADR-011 B.2 lands with WS-A.
//!
//! `mt-facilities` sits above `mt-interp`, so its implementations cannot appear in the static
//! [`super::PRIMITIVES`] table. Every facility primitive therefore has a row in that table whose
//! implementation is [`forward`]: it looks the primitive's name up in the table a host installed
//! with [`install`] (`mt_facilities::install` at start-up) and runs the implementation found
//! there; without an installed table the primitive fails into its method body, as a primitive
//! this binary does not implement would.
//!
//! **Merge note for WS-A.** `PrimitiveRegistry::with(&[&PRIMITIVES, &mt_facilities::PRIMITIVES])`
//! replaces this module: delete the `facilities::forward` rows from `PRIMITIVES`, delete this
//! file and `mt_facilities::install`, and register `mt_facilities::PRIMITIVES` directly. Nothing
//! else depends on the stand-in: the row names, effects and `PrimCall` contract are the same.

use std::collections::HashMap;
use std::sync::OnceLock;

use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimFn, PrimResult, PrimitiveEntry};
use crate::{Interpreter, VmError};

static INSTALLED: OnceLock<HashMap<&'static str, PrimFn>> = OnceLock::new();

/// A second installation was attempted; the first one stays in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlreadyInstalled;

/// Installs the facility table once per process. The entries are matched to the rows of
/// [`super::PRIMITIVES`] by name; a name without a row is unreachable (the compiler resolves
/// `<primitive: #name>` against the rows).
pub fn install(table: &'static [PrimitiveEntry]) -> Result<(), AlreadyInstalled> {
    let map: HashMap<&'static str, PrimFn> = table.iter().map(|e| (e.name, e.fun)).collect();
    INSTALLED.set(map).map_err(|_| AlreadyInstalled)
}

/// Whether a facility table was installed.
pub fn is_installed() -> bool {
    INSTALLED.get().is_some()
}

/// The stand-in implementation of every facility row: dispatches by the row's name.
pub fn forward(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    match INSTALLED.get().and_then(|table| table.get(call.name)) {
        Some(fun) => fun(interp, heap, process, call),
        None => Ok(PrimResult::Fail),
    }
}
