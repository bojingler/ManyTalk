//! Effect classification of the primitives this crate implements (§30.1).
//!
//! The interpreter imports [`PRIMITIVES`] into its primitive table so that every send of a
//! `<primitive: #name>` method carries a checked effect summary established by a trusted
//! primitive (§30.1: "Summaries may be established by trusted primitives"). The names are the
//! Smalltalk selectors used in the `<primitive: #...>` pragmas of `corpus/Web-Server`; the
//! columns are documented for corpus authors in `corpus/Web-Server/PRIMITIVES.md`.

/// The effect categories the runtime distinguishes (§30.1), in the specification's order.
///
/// A primitive is tagged with the strongest category that applies to it. Everything that
/// observes or changes the world outside the image (sockets, clocks, entropy) is an
/// [`ExternalEffect`](Self::ExternalEffect) even when it also suspends the logical process;
/// [`SUSPENDING`] lists the primitives whose completion is asynchronous.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PrimitiveEffect {
    /// Pure computation: no observable effect, replayable.
    PureComputation,
    /// Reads of immutable state (completed values, read-only identity objects).
    ImmutableRead,
    /// Reads and writes of managed (owned or shared) mutable state.
    ManagedReadWrite,
    /// Changes to logical-process state (suspend, resume, priority, dynamic bindings).
    LogicalProcessState,
    /// Authority operations (grants, leases, transfers).
    AuthorityOperation,
    /// Suspension of the logical process without any external observation.
    Suspension,
    /// Independent creation of new logical work (futures, tasks, actors).
    IndependentCreation,
    /// External effects: everything that leaves or enters the image (§30.3, §30.4).
    ExternalEffect,
    /// Reflective modification (code or class changes, §28.3).
    ReflectiveModification,
    /// Diagnostics: observations outside the logical lifecycle APIs (§31).
    Diagnostics,
}

impl PrimitiveEffect {
    /// The category's name as the specification spells it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::PureComputation => "pure computation",
            Self::ImmutableRead => "immutable read",
            Self::ManagedReadWrite => "managed read/write",
            Self::LogicalProcessState => "logical-process state",
            Self::AuthorityOperation => "authority operation",
            Self::Suspension => "suspension",
            Self::IndependentCreation => "independent creation",
            Self::ExternalEffect => "external effect",
            Self::ReflectiveModification => "reflective modification",
            Self::Diagnostics => "diagnostics",
        }
    }

    /// Whether the category must never run speculatively or inside a transaction without an
    /// explicit contract (§30.3): external effects, reflective modification and diagnostics.
    pub const fn is_irrevocable(self) -> bool {
        matches!(
            self,
            Self::ExternalEffect | Self::ReflectiveModification | Self::Diagnostics
        )
    }
}

/// The primitive table: selector of the `<primitive: #...>` pragma and its effect category.
///
/// Arguments and results are described in `corpus/Web-Server/PRIMITIVES.md`; the corresponding
/// pool operations are the variants of [`Operation`](crate::Operation), whose
/// [`primitive_name`](crate::Operation::primitive_name) answers one of these names.
pub static PRIMITIVES: &[(&str, PrimitiveEffect)] = &[
    ("netListen", PrimitiveEffect::ExternalEffect),
    ("netLocalPort", PrimitiveEffect::ExternalEffect),
    ("netAccept", PrimitiveEffect::ExternalEffect),
    // ADR-T01 F row H4 (slice tessera-hood-connect, branch TESSERA): an outgoing connection to a
    // loopback port, the listener's rule held (ADR-008).
    ("netConnect", PrimitiveEffect::ExternalEffect),
    // Row H4's amendment (slice tessera-network): the same, begun and answered at once.
    ("netConnectBegin", PrimitiveEffect::ExternalEffect),
    ("netRead", PrimitiveEffect::ExternalEffect),
    ("netWrite", PrimitiveEffect::ExternalEffect),
    ("netShutdown", PrimitiveEffect::ExternalEffect),
    ("netClose", PrimitiveEffect::ExternalEffect),
    ("clockMonotonicMillis", PrimitiveEffect::ExternalEffect),
    // ADR-T01 F row H13 (slice tessera-hood-clock, branch TESSERA; T43, T46): microseconds since
    // the machine's boot on a clock that counts through sleep — an external input, as the
    // monotonic clock is.
    ("clockContinuousMicros", PrimitiveEffect::ExternalEffect),
    ("clockWallMillis", PrimitiveEffect::ExternalEffect),
    ("clockSleepMillis", PrimitiveEffect::Suspension),
    ("entropyBytes", PrimitiveEffect::ExternalEffect),
    ("fileRead", PrimitiveEffect::ExternalEffect),
    // ADR-021 D.6 (slice WS-E8.4): the whole-file write `manytalk serve --sources-dir` grants —
    // an external effect, refused inside a transaction before effect like every one (§30, §16.6).
    ("fileWrite", PrimitiveEffect::ExternalEffect),
    // ADR-T01 F row H5 (slice tessera-hood-data, branch TESSERA): the data directory `manytalk run
    // --data-dir` grants, and `manytalk test` with a scratch directory of the run's own — external
    // effects, refused inside a transaction before effect as `fileWrite` is (§30, §16.6).
    ("dataAppend", PrimitiveEffect::ExternalEffect),
    ("dataRead", PrimitiveEffect::ExternalEffect),
    ("dataSize", PrimitiveEffect::ExternalEffect),
    ("dataList", PrimitiveEffect::ExternalEffect),
    ("dataDelete", PrimitiveEffect::ExternalEffect),
    ("dataReplace", PrimitiveEffect::ExternalEffect),
    ("dataTruncate", PrimitiveEffect::ExternalEffect),
    // ADR-T01 F row H8 (slice tessera-hood-trust, branch TESSERA): the key and secret directories
    // `manytalk run --keys-dir` and `--secrets-dir` grant, and `manytalk test` with scratch ones —
    // external effects, run on the pool by `mt-trust` (`Operation::Hosted`). The suite's tenth,
    // `trustVerify`, is a pure row of the interpreter's own table, as `sha384Digest` is.
    ("trustKeyGenerate", PrimitiveEffect::ExternalEffect),
    ("trustKeyPublic", PrimitiveEffect::ExternalEffect),
    ("trustKeyDestroy", PrimitiveEffect::ExternalEffect),
    ("trustKeyNames", PrimitiveEffect::ExternalEffect),
    ("trustSign", PrimitiveEffect::ExternalEffect),
    ("trustMac", PrimitiveEffect::ExternalEffect),
    ("trustMacMatches", PrimitiveEffect::ExternalEffect),
    ("trustSecretGenerate", PrimitiveEffect::ExternalEffect),
    ("trustSecretDerive", PrimitiveEffect::ExternalEffect),
    // ADR-T01 F rows H8 and H7 (slice tessera-carrier, branch TESSERA): a connection's secure
    // carrier, one wait for many connections, and the pending places of a listener.
    ("netSecure", PrimitiveEffect::ExternalEffect),
    ("netCarrier", PrimitiveEffect::ExternalEffect),
    ("netExporter", PrimitiveEffect::ExternalEffect),
    ("netRekey", PrimitiveEffect::ExternalEffect),
    ("netReady", PrimitiveEffect::ExternalEffect),
    ("netPending", PrimitiveEffect::ExternalEffect),
    ("netOpened", PrimitiveEffect::ExternalEffect),
];

/// The primitives whose completion is asynchronous: the logical process that invoked them is
/// parked until the pool delivers the completion. Every other primitive in [`PRIMITIVES`]
/// completes in bounded time and may be executed inline by the interpreter.
pub static SUSPENDING: &[&str] = &[
    "netAccept",
    "netConnect",
    "netRead",
    "netWrite",
    "netReady",
    "clockSleepMillis",
];

/// Looks a primitive up by its selector.
pub fn primitive_effect(name: &str) -> Option<PrimitiveEffect> {
    PRIMITIVES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, effect)| *effect)
}

/// Whether the named primitive may suspend the invoking logical process ([`SUSPENDING`]).
pub fn primitive_may_suspend(name: &str) -> bool {
    SUSPENDING.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_suspending_ones_are_known() {
        for (index, (name, _)) in PRIMITIVES.iter().enumerate() {
            assert!(
                !PRIMITIVES[index + 1..]
                    .iter()
                    .any(|(other, _)| other == name),
                "duplicate primitive {name}"
            );
        }
        for name in SUSPENDING {
            assert!(
                primitive_effect(name).is_some(),
                "{name} is not a primitive"
            );
        }
        assert_eq!(
            primitive_effect("clockSleepMillis"),
            Some(PrimitiveEffect::Suspension)
        );
        assert_eq!(
            primitive_effect("entropyBytes"),
            Some(PrimitiveEffect::ExternalEffect)
        );
        assert_eq!(primitive_effect("fileRead:"), None);
        assert_eq!(
            primitive_effect("fileRead"),
            Some(PrimitiveEffect::ExternalEffect)
        );
        assert!(!primitive_may_suspend("fileRead"));
        assert_eq!(
            primitive_effect("fileWrite"),
            Some(PrimitiveEffect::ExternalEffect)
        );
        assert!(!primitive_may_suspend("fileWrite"));
        assert!(primitive_may_suspend("netRead"));
        assert_eq!(
            primitive_effect("netConnect"),
            Some(PrimitiveEffect::ExternalEffect)
        );
        assert!(primitive_may_suspend("netConnect"));
        assert_eq!(
            primitive_effect("netReady"),
            Some(PrimitiveEffect::ExternalEffect)
        );
        assert!(primitive_may_suspend("netReady"));
        assert_eq!(
            primitive_effect("clockContinuousMicros"),
            Some(PrimitiveEffect::ExternalEffect)
        );
        assert!(!primitive_may_suspend("clockContinuousMicros"));
        // ADR-T01 F row H5: the data directory's seven, external effects run on the pool that
        // never park the process for an unbounded time, as `fileRead` and `fileWrite`.
        for name in [
            "dataAppend",
            "dataRead",
            "dataSize",
            "dataList",
            "dataDelete",
            "dataReplace",
            "dataTruncate",
            // ADR-T01 F row H8: the trust suite's nine, as the data directory's.
            "trustKeyGenerate",
            "trustKeyPublic",
            "trustKeyDestroy",
            "trustKeyNames",
            "trustSign",
            "trustMac",
            "trustMacMatches",
            "trustSecretGenerate",
            "trustSecretDerive",
            // ADR-T01 F rows H7 and H8: what a secured connection and a listener's pending places
            // take, each answered at once.
            "netSecure",
            "netCarrier",
            "netExporter",
            "netRekey",
            "netPending",
            "netOpened",
            "netConnectBegin",
        ] {
            assert_eq!(
                primitive_effect(name),
                Some(PrimitiveEffect::ExternalEffect),
                "{name}"
            );
            assert!(!primitive_may_suspend(name), "{name}");
        }
        assert_eq!(primitive_effect("trustVerify"), None);
        assert!(!primitive_may_suspend("netListen"));
        assert!(PrimitiveEffect::ExternalEffect.is_irrevocable());
        assert!(!PrimitiveEffect::Suspension.is_irrevocable());
        assert_eq!(
            PrimitiveEffect::ManagedReadWrite.name(),
            "managed read/write"
        );
    }
}
