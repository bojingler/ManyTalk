//! `trustVerify`: a signature of TESSERA's trust suite checked by a public key
//! (`corpus/Web-Server/PRIMITIVES.md`; TESSERA §6.5.1; branch TESSERA, ADR-T01 F row H8; slice
//! tessera-hood-trust).
//!
//! The one row of the suite that touches no key of this process: a pure function of five completed
//! values, so it runs inside a transaction's attempt and in Level 0's speculative attempts as
//! `sha384Digest` does. The algorithms are the host's ([`crate::Host::trust_verify`]): they are
//! third-party code, which no crate of the runtime links (ADR-007).
//!
//! **One primitive, the whole check**, unpolled, as a digest is: a composite signature of a record
//! of 1 KiB takes about 0.13 ms in a release build, a root signature 0.23 ms, and one over the
//! longest message, 1 MiB, about 1 ms, less than the digest of as much by `sha384Digest`.

use mt_core::Format;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult, int_arg};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// The longest context of a signature (FIPS 204, FIPS 205, RFC 10073), and the longest message.
const MAX_CONTEXT_BYTES: usize = 255;
const MAX_MESSAGE_BYTES: usize = 1 << 20;

/// `SystemTrust class >> primVerify:key:context:message:signature:`: whether the signature (5) is
/// one of the message (4) with the context (3) under the public key (2), by the scheme of kind (1).
/// A key or a signature of another length, or malformed, is `false`. Anything but completed
/// `ByteArray`s, a context or a message over its bound, an unknown kind and a host without the
/// suite fail into the method's body, before any work.
pub fn trust_verify(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let kind = int_arg(call, process, 0).and_then(|kind| u8::try_from(kind).ok());
    let (Some(kind), 5) = (kind, call.arity) else {
        return Ok(PrimResult::Fail);
    };
    let values: [_; 4] = std::array::from_fn(|i| call.arg(process, i + 1));
    let completed = values.iter().all(|&value| {
        interp.is_instance_of_well_known(heap, value, well_known_classes::BYTE_ARRAY)
            && heap.format(value) == Format::Bytes
            && heap.is_completed(value)
    });
    if !completed {
        return Ok(PrimResult::Fail);
    }
    let [public_key, context, message, signature] = values.map(|value| heap.bytes(value));
    if context.len() > MAX_CONTEXT_BYTES || message.len() > MAX_MESSAGE_BYTES {
        return Ok(PrimResult::Fail);
    }
    Ok(
        match interp
            .host
            .trust_verify(kind, public_key, context, message, signature)
        {
            Some(valid) => PrimResult::Return(interp.boolean(valid)),
            None => PrimResult::Fail,
        },
    )
}
