//! The trust suite's keys under the command's grant (TESSERA §6.5.3 "Keys are not home state";
//! ADR-T01 F row H8, slice tessera-hood-trust, on the branch TESSERA; its decision T69).
//!
//! The image names a key and never sees one. `manytalk run --keys-dir <dir>` grants it a directory
//! of key pairs and `--secrets-dir <dir>` one of enrollment secrets — two options, so that a
//! deployment may keep them where one disclosure does not reach both (§6.5.3 "A key and its secret
//! together") —, and `manytalk test` a scratch pair of the run's own
//! ([`crate::host::ScratchData`]). No other command grants either. A primitive whose directory is
//! not granted fails with [`KEYS_NOT_GRANTED`] or [`SECRETS_NOT_GRANTED`] before any work.
//!
//! | Primitive | Arguments | Answer |
//! |---|---|---|
//! | `trustKeyGenerate` | name, kind (1 composite, 2 root) | `ByteArray`, the public key |
//! | `trustKeyPublic` | name | `ByteArray`, or `nil` when there is no such key |
//! | `trustKeyDestroy` | directory (1 key pairs, 2 secrets), name | `nil` |
//! | `trustKeyNames` | directory | `ByteArray`: a line per name, sorted bytewise |
//! | `trustSign` | name, context, message | `ByteArray`, the signature |
//! | `trustMac` | secret's name, info or `nil`, message | `ByteArray` of 48 bytes |
//! | `trustMacMatches` | secret's name, info or `nil`, message, code | SmallInteger 1 or 0 |
//! | `trustSecretGenerate` | name | `nil` |
//! | `trustSecretDerive` | master's name, info, new name | `nil` |
//!
//! All nine are submitted to the blocking pool (`mt_net::Operation::Hosted`): a root signature
//! takes a quarter of a second and every key is read from its file, so no interpreter worker waits
//! in one. The tenth, `trustVerify`, needs no key of this process and no grant: it is a pure row of
//! the interpreter ([`mt_interp::Host::trust_verify`]).
//!
//! The arguments' sizes are looked at before a byte of them is copied. A failure's sentence names
//! neither a directory's path nor what a key holds; it does not reach the image
//! (`corpus/Web-Server/PRIMITIVES.md`, "Failure").

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use mt_core::{Format, Oop};
use mt_heap::Heap;
use mt_interp::HostError;
use mt_net::{HostedOperation, NetError, NetErrorKind, Outcome};
use mt_trust::keys::{KeyPairs, Secrets};
use mt_trust::{MAX_CONTEXT_BYTES, MAX_MESSAGE_BYTES, Scheme, TrustError, code};

use crate::host::integer;

/// Why a primitive on a key pair is refused without a directory of them.
pub const KEYS_NOT_GRANTED: &str = "no directory of key pairs is granted to this image: manytalk run --keys-dir <dir> grants one, and manytalk test a scratch directory of its run";

/// Why a primitive on a secret is refused without a directory of them.
pub const SECRETS_NOT_GRANTED: &str = "no directory of secrets is granted to this image: manytalk run --secrets-dir <dir> grants one, and manytalk test a scratch directory of its run";

/// The longest name of a key, in bytes: a data directory's names' (`mt_net::data`).
const MAX_NAME_BYTES: usize = 128;

/// The key directories a process was granted, open and locked for its life.
#[derive(Default)]
pub struct Grant {
    keys: Option<KeyPairs>,
    secrets: Option<Secrets>,
}

impl fmt::Debug for Grant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Grant")
            .field("keys", &self.keys.is_some())
            .field("secrets", &self.secrets.is_some())
            .finish()
    }
}

impl Grant {
    /// Opens the directories `run` was given, each made when it is missing, for this process alone
    /// (`mt_trust::keys`); `None` when it was given neither. `data`, the image's data directory,
    /// must hold neither and lie in neither: `SystemData` reads and lists what is in it, and a key
    /// is never the image's to read. The error is the command's, naming the option and the path as
    /// it was given.
    pub fn open(
        keys: Option<&Path>,
        secrets: Option<&Path>,
        data: Option<&Path>,
    ) -> Result<Option<Arc<Grant>>, String> {
        if keys.is_none() && secrets.is_none() {
            return Ok(None);
        }
        let mut grant = Grant::default();
        if let Some(given) = keys {
            let refuse = |why: String| format!("--keys-dir {}: {why}", given.display());
            grant.keys = Some(KeyPairs::open(given).map_err(refuse)?);
            apart_from_data(given, data).map_err(refuse)?;
        }
        if let Some(given) = secrets {
            let refuse = |why: String| format!("--secrets-dir {}: {why}", given.display());
            grant.secrets = Some(Secrets::open(given).map_err(refuse)?);
            apart_from_data(given, data).map_err(refuse)?;
        }
        Ok(Some(Arc::new(grant)))
    }

    fn keys(&self) -> Result<&KeyPairs, TrustError> {
        self.keys
            .as_ref()
            .ok_or(TrustError::Argument(KEYS_NOT_GRANTED))
    }

    fn secrets(&self) -> Result<&Secrets, TrustError> {
        self.secrets
            .as_ref()
            .ok_or(TrustError::Argument(SECRETS_NOT_GRANTED))
    }
}

/// Refuses a key directory in the data directory, and one the data directory is in; both exist.
fn apart_from_data(given: &Path, data: Option<&Path>) -> Result<(), String> {
    let Some(data) = data else { return Ok(()) };
    let canonical = |path: &Path| path.canonicalize().map_err(|error| error.to_string());
    let (given, data) = (canonical(given)?, canonical(data)?);
    if given.starts_with(&data) || data.starts_with(&given) {
        return Err(
            "it must not hold the data directory or lie in it: the image reads what is there"
                .to_string(),
        );
    }
    Ok(())
}

/// Which of the two directories a primitive names.
enum Which {
    Keys,
    Secrets,
}

/// Whether `op` is one of the nine primitives of this module.
pub fn is_operation(op: &str) -> bool {
    matches!(
        op,
        "trustKeyGenerate"
            | "trustKeyPublic"
            | "trustKeyDestroy"
            | "trustKeyNames"
            | "trustSign"
            | "trustMac"
            | "trustMacMatches"
            | "trustSecretGenerate"
            | "trustSecretDerive"
    )
}

/// The pool's operation for the primitive `op` with `args` (`args[0]` is the receiver): refused
/// without its grant, and every argument within its bound, before anything runs.
pub fn operation(
    grant: Option<Arc<Grant>>,
    heap: &Heap,
    op: &str,
    args: &[Oop],
) -> Result<HostedOperation, HostError> {
    let arg = |i: usize| args.get(i).copied().ok_or(HostError::Unsupported);
    let name = |i: usize| -> Result<String, HostError> {
        String::from_utf8(bounded(heap, arg(i)?, MAX_NAME_BYTES)?)
            .map_err(|_| HostError::Unsupported)
    };
    let info = |i: usize| bounded(heap, arg(i)?, code::MAX_INFO_BYTES);
    let optional_info = |i: usize| -> Result<Option<Vec<u8>>, HostError> {
        if arg(i)? == heap.nil() {
            Ok(None)
        } else {
            info(i).map(Some)
        }
    };
    let message = |i: usize| bounded(heap, arg(i)?, MAX_MESSAGE_BYTES);
    let which = |i: usize| match integer(arg(i)?)? {
        1 => Ok(Which::Keys),
        2 => Ok(Which::Secrets),
        _ => Err(HostError::Unsupported),
    };
    let grant = grant.unwrap_or_default();
    let keys = || grant.keys().map(drop).map_err(refused);
    let secrets = || grant.secrets().map(drop).map_err(refused);
    Ok(match op {
        "trustKeyGenerate" => {
            keys()?;
            let name = name(1)?;
            let scheme = u8::try_from(integer(arg(2)?)?)
                .ok()
                .and_then(scheme)
                .ok_or(HostError::Unsupported)?;
            hosted("trustKeyGenerate", move || {
                let public_key = grant.keys()?.generate(&name, scheme)?;
                Ok(Outcome::HostedBytes(Some(public_key)))
            })
        }
        "trustKeyPublic" => {
            keys()?;
            let name = name(1)?;
            hosted("trustKeyPublic", move || {
                grant.keys()?.public_key(&name).map(Outcome::HostedBytes)
            })
        }
        "trustKeyDestroy" => {
            let which = which(1)?;
            match which {
                Which::Keys => keys()?,
                Which::Secrets => secrets()?,
            }
            let name = name(2)?;
            hosted("trustKeyDestroy", move || {
                match which {
                    Which::Keys => grant.keys()?.destroy(&name),
                    Which::Secrets => grant.secrets()?.destroy(&name),
                }
                .map(|()| Outcome::HostedDone)
            })
        }
        "trustKeyNames" => {
            let which = which(1)?;
            match which {
                Which::Keys => keys()?,
                Which::Secrets => secrets()?,
            }
            hosted("trustKeyNames", move || {
                let names = match which {
                    Which::Keys => grant.keys()?.names(),
                    Which::Secrets => grant.secrets()?.names(),
                }?;
                Ok(Outcome::HostedBytes(Some(lines(&names))))
            })
        }
        "trustSign" => {
            keys()?;
            let name = name(1)?;
            let context = bounded(heap, arg(2)?, MAX_CONTEXT_BYTES)?;
            let message = message(3)?;
            hosted("trustSign", move || {
                let signature = grant.keys()?.sign(&name, &context, &message)?;
                Ok(Outcome::HostedBytes(Some(signature)))
            })
        }
        "trustMac" => {
            secrets()?;
            let name = name(1)?;
            let info = optional_info(2)?;
            let message = message(3)?;
            hosted("trustMac", move || {
                let code = grant.secrets()?.mac(&name, info.as_deref(), &message)?;
                Ok(Outcome::HostedBytes(Some(code.to_vec())))
            })
        }
        "trustMacMatches" => {
            secrets()?;
            let name = name(1)?;
            let info = optional_info(2)?;
            let message = message(3)?;
            let code = arg(4)?;
            if !is_bytes(heap, code) {
                return Err(HostError::Unsupported);
            }
            // A code of another length matches nothing: a longer one is not copied, and none is empty.
            let code = bounded(heap, code, code::SECRET_BYTES).unwrap_or_default();
            hosted("trustMacMatches", move || {
                grant
                    .secrets()?
                    .mac_matches(&name, info.as_deref(), &message, &code)
                    .map(Outcome::HostedTruth)
            })
        }
        "trustSecretGenerate" => {
            secrets()?;
            let name = name(1)?;
            hosted("trustSecretGenerate", move || {
                grant.secrets()?.generate(&name)?;
                Ok(Outcome::HostedDone)
            })
        }
        "trustSecretDerive" => {
            secrets()?;
            let (master, info, name) = (name(1)?, info(2)?, name(3)?);
            hosted("trustSecretDerive", move || {
                grant.secrets()?.derive(&master, &info, &name)?;
                Ok(Outcome::HostedDone)
            })
        }
        _ => return Err(HostError::Unsupported),
    })
}

/// The scheme a primitive's kind names: 1 the composite, 2 the root's.
pub fn scheme(kind: u8) -> Option<Scheme> {
    match kind {
        1 => Some(Scheme::Composite),
        2 => Some(Scheme::Root),
        _ => None,
    }
}

fn hosted(
    name: &'static str,
    run: impl Fn() -> Result<Outcome, TrustError> + Send + Sync + 'static,
) -> HostedOperation {
    HostedOperation::new(name, move || run().map_err(net_error))
}

fn net_error(error: TrustError) -> NetError {
    use std::io::ErrorKind;
    let kind = match &error {
        TrustError::Argument(_) => NetErrorKind::InvalidArgument,
        TrustError::Exists => NetErrorKind::Io(ErrorKind::AlreadyExists),
        TrustError::Missing => NetErrorKind::Io(ErrorKind::NotFound),
        TrustError::WrongKind | TrustError::Damaged(_) => NetErrorKind::Io(ErrorKind::InvalidData),
        TrustError::Io(kind) => NetErrorKind::Io(*kind),
        _ => NetErrorKind::Io(ErrorKind::Other),
    };
    NetError::new(kind, error.to_string())
}

fn refused(error: TrustError) -> HostError {
    HostError::Io(error.to_string())
}

fn is_bytes(heap: &Heap, oop: Oop) -> bool {
    oop.is_reference() && heap.format(oop) == Format::Bytes
}

/// The bytes of a byte-object argument, at most `most` of them.
fn bounded(heap: &Heap, oop: Oop, most: usize) -> Result<Vec<u8>, HostError> {
    if !is_bytes(heap, oop) {
        return Err(HostError::Unsupported);
    }
    let bytes = heap.logical_bytes(oop);
    if bytes.len() > most {
        return Err(HostError::Io(format!(
            "an argument is {} bytes, and at most {most} are taken",
            bytes.len()
        )));
    }
    Ok(bytes.to_vec())
}

/// `names` as `trustKeyNames` answers them, a line feed after each.
fn lines(names: &[String]) -> Vec<u8> {
    names
        .iter()
        .flat_map(|name| name.bytes().chain(*b"\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key directories stand apart from the data directory and from each other, and a refusal
    /// names the option and the path as given.
    #[test]
    fn the_directories_are_apart_and_one_process_has_them() {
        let dir = std::env::temp_dir().join(format!("manytalk-trust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (keys, secrets, data) = (dir.join("keys"), dir.join("secrets"), dir.join("data"));
        std::fs::create_dir_all(&data).unwrap();
        assert!(Grant::open(None, None, Some(&data)).unwrap().is_none());
        let grant = Grant::open(Some(&keys), Some(&secrets), Some(&data))
            .unwrap()
            .unwrap();
        assert_eq!(format!("{grant:?}"), "Grant { keys: true, secrets: true }");
        let refusal = |keys: Option<&Path>, secrets: Option<&Path>| {
            Grant::open(keys, secrets, Some(&data)).unwrap_err()
        };
        let again = refusal(Some(&keys), None);
        assert!(
            again.starts_with(&format!("--keys-dir {}: in use", keys.display())),
            "{again}"
        );
        drop(grant);
        // One directory is not both.
        let both = refusal(Some(&keys), Some(&keys));
        assert!(
            both.starts_with("--secrets-dir ") && both.contains("given twice"),
            "{both}"
        );
        // Neither lies in the data directory, however it is named, nor holds it.
        let inside = refusal(None, Some(&data.join("secrets")));
        assert!(
            inside.contains("must not hold the data directory or lie in it"),
            "{inside}"
        );
        let named = refusal(
            Some(&dir.join("keys").join("..").join("data").join("k")),
            None,
        );
        assert!(
            named.starts_with("--keys-dir ") && named.contains("lie in it"),
            "{named}"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            let around = refusal(Some(&dir), None);
            assert!(
                around.contains("must not hold the data directory"),
                "{around}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_nine_are_the_tables() {
        let mut rows = 0;
        for (name, effect) in mt_net::PRIMITIVES {
            if name.starts_with("trust") {
                rows += 1;
                assert!(is_operation(name), "{name}");
                assert_eq!(*effect, mt_net::PrimitiveEffect::ExternalEffect);
            }
        }
        assert_eq!(rows, 9);
        assert!(!is_operation("trustVerify"));
    }

    #[test]
    fn an_error_keeps_its_sentence_and_names_no_path() {
        let error = net_error(TrustError::Damaged("machine".to_string()));
        assert_eq!(
            error.kind,
            NetErrorKind::Io(std::io::ErrorKind::InvalidData)
        );
        assert_eq!(
            error.message,
            "the file machine is damaged or no key file, and is not used"
        );
    }
}
