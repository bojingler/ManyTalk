//! An executable model of TESSERA's machine trust on `stateright` (TM7's slice 7k, the branch's
//! decision T27; slice 7o for the tenth draft, slice 7r for the eleventh and the twelfth): the
//! credential floor, enrollment and key rotation of §6.5.3, with the opening and the ending of a
//! secure channel of §6.5.4, as far as they have interleavings. §7.8 leaves machine trust out of
//! its model on purpose (L2817: "Machine trust is assumed, and said to be"), and §7.10 tests the
//! layer; this model is the port's own addition to both. Written from the specification (v1.6's
//! fourteenth draft, which changed nothing that is modelled here since the twelfth, with Appendix
//! A.1 of edition 18) alone, never from the implementation; line
//! numbers are the specification's, and "R9.3" to "R9.6" are the appendix's.
//!
//! # What is modelled
//!
//! **Cryptography is abstract.** A key pair is a name, and who holds its private half is a fact of
//! the state; a request names only keys that its sender holds; a code verifies where its sender
//! holds the secret of the number that it names. A credential is its epoch, its machine and its key
//! (L1883), a floor statement its sequence, its epoch, the credentials that it revokes and whether
//! the old suite is retired. A binding is the connection that a request was made for.
//!
//! **The issuer** keeps the newest epoch, its floor statement, whether the epoch was advanced early
//! for that floor (L1850), an enrollment record for each machine (number, enabled, certified key,
//! contested mark; L1864), two rotation orders (L1927), the digest of every key that it certified
//! and what it issued. It judges an enrollment (L1875–L1881), a rotation (L1930–L1937) and a
//! renewal (L1916, L1921). An operator revokes one credential, which disables its record (L1892),
//! disables a record, provisions again once no credential of the machine stands, places and
//! withdraws an order, retires the old suite, and gives a new secret where the master secret was
//! lost, saying whether the record holds a certified key (L1866). The issuer advances the epoch,
//! raises the floor, and is forced to raise it by a full list (L1846–L1850). The revocation or the
//! key rotation that forces it waits until each machine in reach has a credential of the newest
//! epoch, or has not asked for one by the opening deadline, which runs from the revocation or from
//! the first request of the rotation (L1848).
//!
//! **A machine** keeps its key pair, the new pair and the order of a rotation that it asks for, its
//! credential and its floor. What it asks for next is what the text has it ask: the same rotation
//! again while it has no answer (L1870, L1939), a renewal while its floor accepts its credential,
//! and else an enrollment, over the key of its last credential. While its rotation has no answer it
//! should renew over its old key, on a channel of its own (L1929). A machine with an old floor,
//! whose opening the issuer refuses without a word, enrolls too (L1868). It may lose its key pair,
//! be out of the issuer's reach, and crash between any two steps.
//!
//! **The network** loses a request or an answer at any time, replays a recorded request on another
//! connection, holds a request back, and brings a machine any statement signed so far, in any order
//! and again (`meeting`). **A second party** holds two keys of its own, and what a run lets it
//! copy: a machine's secret, or its private key. With them it enrolls, rotates, renews, and opens
//! channels, whenever it likes. **Channels** run between two machines, or from the second party to
//! one; an opening carries a floor each way, and a record may arrive and stay unread.
//!
//! **Bounds.** One to three machines, epochs to 3 (to 5 where a run counts the credentials that
//! stand), statements to a sequence of 5, a bound on revocations of 1 or 2 where the forced rise
//! matters, and each event at most as often as a run's budget says. Within them the whole graph is
//! searched. A run that would pass its number of steps fails, and is not cut off in silence; one
//! that lacks a case that it is there for fails too (the witnesses `W_…`). A few runs begin with
//! given steps (`after`), where every way to that point would be a large search for one case.
//!
//! # What is checked
//!
//! In every reachable state:
//!
//! - **(1)** one certified key for an identity, and every credential that stands is over it (L1881,
//!   L1920, L1945);
//! - **(2)** a key that a rotation replaced is never certified again; **(2b)** nor, once its machine
//!   was provisioned again, a key of an earlier number; **(2c)** and no key is certified for two
//!   machines (L1880, L1920, L3114);
//! - **(3)** no machine's floor lowers its epoch or drops a revocation at or above it (L1846);
//!   **(3c)** a machine holds, whole, the statement of highest sequence that it met, so that two
//!   that met the same ones hold the same (L3168–L3172, L3181); **(3s)** none accepts a retired
//!   suite under a later statement than the one that retired it (L2033);
//! - **(4)** the issuer holds, after a crash too, what it gave out (L1883, L1937);
//! - **(5)** one transition for an order, which must be unused, not withdrawn and of that machine;
//!   its repeat is answered with a credential over the new key (L1931, L1939). That a repeated
//!   request gets the *same* credential at one epoch holds by the form of a credential here;
//! - **(6)** after the first enrollment a secret alone yields nothing (L1880, L1896); **(6k)** a
//!   private key without the secret takes no enrollment and no rotation (L1955);
//! - **(7)** no machine is locked out: from every state its own rules, run against an issuer that
//!   answers, bring it a credential that stands, where its record is enabled under its number, it
//!   has not lost its key pair, and no second party took the identity or had the machine's own key
//!   certified for another; **(7r)** a machine provisioned again is let in when it asks (L3113);
//! - **(8)** no channel stays open, and nothing that arrived is acted on, where the floor of the
//!   machine at that end refuses either credential (L1976, L3180);
//! - **(9a)** each request of a holder of the secret that is refused for its key marks the record,
//!   for good (L1910, L1912); **(9b)** no request of an honest machine that has lost nothing does,
//!   but one that the network held back until a rotation had replaced its key (L1910);
//! - **(10)** an excluded machine is issued nothing until it is provisioned again (L1892);
//! - **(11)** a rotation's transition is held whole or not at all, by the four halves of L3138;
//! - **(12)** no statement lists more than the bound (L1848);
//! - **(13)** no rise of the floor refuses a machine that is in reach and asked in time: within the
//!   rotation period (L1846), or the opening deadline of a forced rise (L1848, L3088), so that it
//!   need not enroll (L3093). One that asks for a rotation without its new secret, and does not
//!   renew meanwhile, has not asked (L1866, L3089);
//! - **(14)** nothing is issued that the floor refuses, or renewed under such (L1883, L1887);
//! - **(15)** at most three credentials of a machine stand at once (L1593);
//! - **(16)** two machines open a channel at once where the newer of their floors accepts both
//!   credentials, at a first contact and after a renewal (L1971, L3047);
//! - **(17)** the revocation that forces the floor up, or the key rotation, is held up for an
//!   opening deadline at most (L1848, L3089).
//!
//! [`Epochs`] is a small model of its own, of the epochs and the floor in time: at most three epochs
//! stand, and no credential serves past two rotation periods (L1846, L3173).
//!
//! **What a SHOULD means here.** It binds no machine, so a property that rests on one says so. The
//! machines' own rules turn on two:
//!
//! - A machine renews while its rotation waits (L1929, L1866). Where a run is `meanwhile`, whether
//!   it does is open in each state, so that what holds there holds for the machine that renews and
//!   for the one that does not. The other runs have only the one that does not. Where a run is
//!   `steady`, each renews within the opening deadline of a forced rise: §7.10's case L3090, and
//!   the machine without its new secret that stays in service (L1866). In these runs one that does
//!   not renew breaks (13) alone: `a_machine_that_does_not_renew_meanwhile_is_refused`.
//! - A machine that cannot open a channel to the issuer enrolls (L1868). In every run it does, and
//!   (7) rests on it: `fault_a_machine_that_waits_where_the_issuer_refuses_it`.
//!
//! # What is assumed
//!
//! Provisioning is a trusted step (L1862), here one event at the issuer and at the machine, or two
//! where a run has the machine take it in later (`posted`); what is brought to a machine replaces
//! what it has not taken in. A rotation period is long enough for a machine in reach: the floor
//! rises to an epoch only when each of them that the issuer would renew holds a credential of it.
//! The opening deadline of a forced rise is long enough for one that asks: it passes only once each
//! machine in reach has asked for what its rules have it ask, and was answered where the issuer
//! can. It passes, but where a run is `steady`, a machine whose secret the issuer takes no more and
//! one whose rotation waits for the same rise; and, as often as a run says, one that did not ask
//! (`QUIET`). The wait of a key rotation outlives the connection of its first request. One forced
//! rise is waited for at a time. A machine may renew from the moment that it learned of an order, a
//! little before L1929 has it. A regular advance of the epoch waits for the floor to have
//! risen to the newest one, as L1846 has it in time. A request that its machine has given up is
//! judged no more, unless the run has it held back. Storage keeps what it acknowledged. A second
//! party's request is one step, of which it loses no answer. The issuer's own machine always holds
//! a credential that stands.
//!
//! # Deliberate faults
//!
//! Each [`Fault`] breaks one rule, and the tests named `fault_…` name the properties that it must
//! break, find each by the exhaustive search, and print a shortest run to it. The variants that the
//! tenth draft added to §7.10's list, the last of which the eleventh made two:
//!
//! | Line | Test |
//! |---|---|
//! | L3222, an initiator's proof that names the responder's credential | `fault_an_initiator_that_names_the_responder` |
//! | L3223, a sender that waits for a peer that does not read | none: nobody waits for bytes to be taken here. The port's `TesseraConnectionsTest` has it (`testAPeerThatDoesNotReadHoldsNobodyUp`) |
//! | L3224, a first enrollment over a key certified before | `fault_a_first_enrollment_over_a_key_certified_before` |
//! | L3225, a first enrollment decided by the provisioning number | `fault_a_first_enrollment_by_the_number` |
//! | L3226, a machine provisioned again while a credential of it stands | `fault_provisioned_again_beside_a_credential` |
//! | L3227, a new key pair stored without its order | `fault_a_key_pair_stored_without_its_order` |
//! | L3228, a machine that refuses a higher epoch for an omitted revocation | `fault_a_machine_that_refuses_every_omission` |
//! | L3229, a floor statement that drops a retired suite | `fault_a_retired_suite_dropped` |
//! | L3230, a floor that rises only at the next advance | `fault_a_floor_that_rises_at_an_advance_alone` |
//! | L3231, a rotation period counted from a regular advance alone | `fault_a_period_from_a_regular_advance_alone` |
//!
//! The rules that the eleventh and the twelfth draft added have no variant in that list. Here they
//! have:
//!
//! | Rule | Test, and what it breaks |
//! |---|---|
//! | L1848, a forced rise waits an opening deadline at most | `fault_a_forced_rise_that_waits_without_end`: (17) |
//! | L1929, a renewal tells nothing of the rotation | `fault_a_renewal_that_ends_a_rotation`: (7), (9b) |
//! | L1866, a new secret says whether the record holds a certified key | `fault_a_new_secret_that_does_not_say`: (7), (9b) |
//! | L1929, a machine renews while its rotation waits (a SHOULD) | `a_machine_that_does_not_renew_meanwhile_is_refused`: (13) |
//!
//! L3221, a decoder that follows nesting without bound (since the thirteenth draft), is about bytes, of
//! which this model has none: `tessera/docs/conformance-0b.md` says what was run in its place.
//!
//! # Open in the text
//!
//! Nothing that this model checks: the tenth, the eleventh and the twelfth draft answered what it
//! had found. A test named `finding_…` is for what follows where the text says nothing, or two
//! things.
//!
//! # Not modelled, and why
//!
//! Signatures, codes, the order in which they are checked, and the answers' own proofs: abstract
//! here (L2817), and §7.10's to test. The issuer's machine in an answer, and the machine that is
//! its own issuer. Roles, which are fixed, so that a change of roles between two issues is not
//! seen. The bounds on pending connections, the pools, the deadlines but for that of a forced rise,
//! the unsent bound and the rekey of a channel (§6.5.4 L1975, L1978–L1983): they decide no trust;
//! that a rekey keeps no channel follows here from channels being bound to the credentials that
//! opened them. Credential records, statements that a machine signs, and staged evidence (§6.5.5).
//! The change of the suite itself (§6.5.6) beyond the retired suite that a statement carries. A
//! second recovery lineage, its trust root and its provisioning (§6.4.3). An operator's requests as
//! keyed requests with outcomes of their own (§6.3): each is one event. The mark cleared by an
//! operator (L1912), and the notice that a deployment gives. Progress under a fairness assumption:
//! (7) and (16) are runs of the machines' own rules from each state, and not a claim about every
//! fair behaviour.

use std::collections::HashMap;
use std::collections::VecDeque;
use std::collections::hash_map::Entry;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use stateright::{Checker, HasDiscoveries, Model, Property};

// ----- the properties ----------------------------------------------------------------------------

const P1: u32 = 1;
const P2: u32 = 1 << 1;
const P2B: u32 = 1 << 2;
const P3: u32 = 1 << 3;
const P3C: u32 = 1 << 4;
const P3S: u32 = 1 << 5;
const P4: u32 = 1 << 6;
const P5: u32 = 1 << 7;
const P6: u32 = 1 << 8;
const P6K: u32 = 1 << 9;
const P7: u32 = 1 << 10;
const P7R: u32 = 1 << 11;
const P8: u32 = 1 << 12;
const P9A: u32 = 1 << 13;
const P9B: u32 = 1 << 14;
const P10: u32 = 1 << 15;
const P11: u32 = 1 << 16;
const P12: u32 = 1 << 17;
const P13: u32 = 1 << 18;
const P14: u32 = 1 << 19;
const P15: u32 = 1 << 20;
const P16: u32 = 1 << 21;
const P2C: u32 = 1 << 22;
const P17: u32 = 1 << 23;

/// Each property by its bit; the header says what each means and where the text has it.
const PROPERTIES: [(u32, &str); 24] = [
    (
        P1,
        "(1) one holder: one certified key, and every credential that stands is over it",
    ),
    (
        P2,
        "(2) a key that a rotation replaced is never certified again",
    ),
    (
        P2B,
        "(2b) nor a key of an earlier number, once its machine was provisioned again",
    ),
    (P2C, "(2c) no key is certified for two machines"),
    (
        P3,
        "(3) no machine's floor lowers its epoch or drops a revocation at or above it",
    ),
    (
        P3C,
        "(3c) a machine holds the statement of highest sequence that it met, whole",
    ),
    (P3S, "(3s) a retired suite is never accepted again"),
    (
        P4,
        "(4) the issuer holds, after a crash too, what it gave out",
    ),
    (
        P5,
        "(5) one transition for an order, unused and of that machine; its repeat is answered",
    ),
    (
        P6,
        "(6) after the first enrollment a secret alone yields nothing",
    ),
    (
        P6K,
        "(6k) a private key without the secret takes no enrollment and no rotation",
    ),
    (
        P7,
        "(7) from every state, once the issuer answers, a machine gets a credential that stands",
    ),
    (
        P7R,
        "(7r) a machine provisioned again is let in when it asks",
    ),
    (
        P8,
        "(8) no channel kept, and nothing acted on, under a credential that the floor refuses",
    ),
    (
        P9A,
        "(9a) a holder of the secret refused for its key marks the record, for good",
    ),
    (
        P9B,
        "(9b) no request of an honest machine marks the record, but a late one over a replaced key",
    ),
    (
        P10,
        "(10) an excluded machine is issued nothing until it is provisioned again",
    ),
    (
        P11,
        "(11) the issuer holds a rotation's transition whole or not at all",
    ),
    (P12, "(12) a floor statement lists no more than the bound"),
    (
        P13,
        "(13) a rise of the floor refuses no machine in reach that asked in time",
    ),
    (
        P14,
        "(14) no credential is issued, or renewed under one, that the issuer's floor refuses",
    ),
    (
        P15,
        "(15) at most three credentials of a machine stand at once",
    ),
    (
        P16,
        "(16) two machines that the newer of their floors accepts open a channel",
    ),
    (
        P17,
        "(17) what forces the floor up waits for it an opening deadline at most",
    ),
];

fn name_of(bit: u32) -> &'static str {
    PROPERTIES
        .iter()
        .find(|(b, _)| *b == bit)
        .map(|(_, n)| *n)
        .expect("a property")
}

fn names_of(bits: u32) -> Vec<&'static str> {
    PROPERTIES
        .iter()
        .filter(|(b, _)| bits & b != 0)
        .map(|(_, n)| *n)
        .collect()
}

// ----- keys, credentials, statements -------------------------------------------------------------

const MACHINES: usize = 3;
/// The keys that one machine may generate in a run.
const OWN: u8 = 5;
/// The first of the second party's own keys.
const PARTY: u8 = MACHINES as u8 * OWN;
const KEYS: u8 = PARTY + 2;
const EPOCHS: u8 = 5;

/// A key pair, named by who generated it. Who holds its private half is a fact of the state.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key(u8);

impl Key {
    fn of_party(self) -> bool {
        self.0 >= PARTY
    }

    fn bit(self) -> u32 {
        1 << self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.of_party() {
            write!(f, "party.k{}", self.0 - PARTY + 1)
        } else {
            write!(f, "m{}.k{}", self.0 / OWN, self.0 % OWN + 1)
        }
    }
}

/// A machine credential. Its identity is its epoch, its machine and its key (§6.5.3 L1883; the
/// roles do not change in this model).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Cred(u8);

impl Cred {
    fn new(epoch: u8, m: usize, key: Key) -> Self {
        debug_assert!((1..=EPOCHS).contains(&epoch));
        Self(((epoch - 1) * MACHINES as u8 + m as u8) * KEYS + key.0)
    }

    fn epoch(self) -> u8 {
        self.0 / KEYS / MACHINES as u8 + 1
    }

    fn machine(self) -> usize {
        usize::from(self.0 / KEYS) % MACHINES
    }

    fn key(self) -> Key {
        Key(self.0 % KEYS)
    }
}

impl fmt::Debug for Cred {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cred(epoch {}, m{}, {:?})",
            self.epoch(),
            self.machine(),
            self.key()
        )
    }
}

/// A set of credentials.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Creds([u128; 2]);

impl Creds {
    fn one(c: Cred) -> Self {
        let mut set = Self::default();
        set.0[usize::from(c.0 >> 7)] = 1 << (c.0 & 127);
        set
    }

    fn has(self, c: Cred) -> bool {
        self.0[usize::from(c.0 >> 7)] >> (c.0 & 127) & 1 != 0
    }

    fn and(self, other: Self) -> Self {
        Self([self.0[0] | other.0[0], self.0[1] | other.0[1]])
    }

    fn both(self, other: Self) -> Self {
        Self([self.0[0] & other.0[0], self.0[1] & other.0[1]])
    }

    fn minus(self, other: Self) -> Self {
        Self([self.0[0] & !other.0[0], self.0[1] & !other.0[1]])
    }

    fn within(self, other: Self) -> bool {
        self.minus(other).is_empty()
    }

    fn is_empty(self) -> bool {
        self.0 == [0, 0]
    }

    fn len(self) -> u32 {
        self.0[0].count_ones() + self.0[1].count_ones()
    }

    fn iter(self) -> impl Iterator<Item = Cred> {
        let mut left = self.0;
        std::iter::from_fn(move || {
            let word = left.iter().position(|w| *w != 0)?;
            let bit = left[word].trailing_zeros() as u8;
            left[word] &= left[word] - 1;
            Some(Cred((word as u8) << 7 | bit))
        })
    }

    fn only(self, keep: impl Fn(Cred) -> bool) -> Self {
        self.iter()
            .filter(|c| keep(*c))
            .fold(Self::default(), |set, c| set.and(Self::one(c)))
    }

    fn at_or_above(self, epoch: u8) -> Self {
        self.only(|c| c.epoch() >= epoch)
    }

    fn of(self, m: usize) -> Self {
        self.only(|c| c.machine() == m)
    }

    fn over(self, key: Key) -> Self {
        self.only(|c| c.key() == key)
    }
}

impl fmt::Debug for Creds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

/// A floor statement (§6.5.3 L1846; R9.3 `FLOOR`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Floor {
    seq: u8,
    epoch: u8,
    revoked: Creds,
    /// The deployment's old suite is retired (§6.5.6).
    retired: bool,
}

impl Floor {
    fn refuses(&self, c: Cred) -> bool {
        c.epoch() < self.epoch || self.revoked.has(c)
    }
}

// ----- the configuration -------------------------------------------------------------------------

/// How often an event may happen in a run, by index into [`Config::left`].
const AWAY: usize = 0;
const REVOKE: usize = 1;
const DISABLE: usize = 2;
const PROVISION: usize = 3;
const MASTER: usize = 4;
const ORDER: usize = 5;
const WITHDRAW: usize = 6;
const LATE: usize = 7;
const REPLAY: usize = 8;
const ICRASH: usize = 9;
const MCRASH: usize = 10;
const SECRET: usize = 11;
const KEY: usize = 12;
const LOSE: usize = 13;
const RETIRE: usize = 14;
const OPEN: usize = 15;
const SEND: usize = 16;
const OTHER: usize = 17;
const QUIET: usize = 18;
const BUDGETS: usize = 19;

/// A rule broken on purpose; the test of each has its section.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault {
    None,
    AnswerBeforeStore,
    TornTransition(u8),
    EpochFirst {
        equal_replaces: bool,
    },
    InstallInTwoSteps,
    RenewalOverAnotherKey,
    RenewalUnderARefused,
    /// `beside`: and the issuer provisions a machine again while a credential of it stands.
    SkipOneHolder {
        beside: bool,
    },
    SkipCertifiedKey,
    RevokeCurrentOnly,
    OrderUsedTwice,
    AnyOrder,
    RepeatRefused,
    UsedOrdersForgotten,
    /// The digests of the certified keys: none is kept, or those of the replaced keys alone.
    KeysForgotten {
        but_replaced: bool,
    },
    FirstOverAnyKey,
    RotationToAnyKey,
    ThirdKey,
    OldKeyDestroyed,
    FirstKeyNotStored,
    OrderNotStored,
    RenewalEndsRotation,
    RefusalAsProof,
    PendingKept,
    ExclusionLeavesEnabled,
    ProvisionedBesideOne,
    RiseEarly,
    AdvanceBeforeTheRise,
    ForcedAtOnce,
    WaitsWithoutEnd,
    NoAdvanceAhead,
    RefusesAnyOmission,
    /// The issuer's statement leaves out what an earlier one revoked, as it raises the epoch or
    /// where the epoch stands; `judged`: a machine refuses the second, as its rule has it.
    Withdraws {
        rise: bool,
        judged: bool,
    },
    /// The issuer's statement leaves out a suite that an earlier one retired.
    SuiteDropped {
        judged: bool,
    },
    WaitsWhereRefused,
    NoCode,
    AnyNumber,
    FirstByNumber,
    NewSecretClearsKey,
    /// A machine that is not told whether its record holds a certified key: it keeps its key pair
    /// whenever it is given a new secret, or discards it.
    NewSecretBlind {
        keeps: bool,
    },
    NoBinding,
    NoMark,
    MarkVolatile,
    MarkRefuses,
    OnlyThePeer,
    OwnNewest,
    UnreadKept,
    JudgedBeforeInstalled,
    /// `known`: an initiator starts with the credential that each peer has at first.
    InitiatorNamesPeer {
        known: bool,
    },
}

/// How a machine renews while its rotation waits (L1929): whether it does is open in each state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Meanwhile {
    Never,
    /// The request and the answer are one step.
    InOneStep,
    /// Each is a step, between any two of the rotation's, and may be lost.
    InSteps,
}

#[derive(Clone, Debug)]
struct Config {
    machines: usize,
    /// Each machine starts enrolled, at epoch 1; otherwise provisioned and no more.
    enrolled: bool,
    /// The last sequence and the last epoch of a run: an event that would pass one is not taken.
    seqs: u8,
    epochs: u8,
    /// The profile's bound on the revocations of a floor statement (L1848).
    bound: u8,
    left: [u8; BUDGETS],
    /// The machines stay out of the issuer's reach: they meet statements, and ask for nothing.
    apart: bool,
    /// A machine's exchange with the issuer is one step, and no answer is lost.
    swift: bool,
    /// The steps after which a run is given up as too large.
    steps: usize,
    /// Any statement signed so far may reach any machine at any time.
    meet: bool,
    /// The second party may take a machine's secret before its first enrollment.
    window: bool,
    /// A machine may enroll while its floor and the issuer's accept its credential, because it
    /// cannot open a channel to the issuer for another reason (L1868).
    may: bool,
    /// A rotation period may end before a machine that asks for a rotation, and does not renew
    /// meanwhile, has its new secret (L1866).
    late_secret: bool,
    /// Whether a machine can renew over its old key while its rotation has no answer (L1929).
    beside: Meanwhile,
    /// Each machine that gets no answer to its rotation does renew meanwhile, as it should (L1929),
    /// within the deadline of a forced rise.
    steady: bool,
    /// What an operator brings to a machine, when it is provisioned again, reaches it later.
    posted: bool,
    /// Orders are placed before any machine is provisioned again, and not after.
    orders_first: bool,
    /// The steps that a run begins with, in place of a search of every way to where they lead.
    after: Vec<Action>,
    fault: Fault,
}

impl Config {
    fn new(machines: usize, enrolled: bool) -> Self {
        Self {
            machines,
            enrolled,
            seqs: 5,
            epochs: 3,
            bound: 9,
            left: [0; BUDGETS],
            apart: false,
            swift: false,
            steps: 3_000_000,
            meet: false,
            window: false,
            may: false,
            late_secret: false,
            beside: Meanwhile::Never,
            steady: false,
            posted: false,
            orders_first: false,
            after: Vec::new(),
            fault: Fault::None,
        }
    }

    fn with(mut self, budget: usize, n: u8) -> Self {
        self.left[budget] = n;
        self
    }

    fn bound(mut self, bound: u8) -> Self {
        self.bound = bound;
        self
    }

    fn epochs(mut self, epochs: u8) -> Self {
        self.epochs = epochs;
        self
    }

    fn seqs(mut self, seqs: u8) -> Self {
        self.seqs = seqs;
        self
    }

    fn meeting(mut self) -> Self {
        self.meet = true;
        self
    }

    fn apart(mut self) -> Self {
        self.apart = true;
        self
    }

    fn swift(mut self) -> Self {
        self.swift = true;
        self
    }

    fn steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    fn meanwhile(mut self) -> Self {
        self.beside = Meanwhile::InOneStep;
        self
    }

    fn after(mut self, steps: &[Action]) -> Self {
        self.after = steps.to_vec();
        self
    }

    fn posted(mut self) -> Self {
        self.posted = true;
        self
    }

    fn window(mut self) -> Self {
        self.window = true;
        self
    }

    fn faulty(mut self, fault: Fault) -> Self {
        self.fault = fault;
        self
    }

    fn is(&self, fault: Fault) -> bool {
        self.fault == fault
    }
}

// ----- the state ---------------------------------------------------------------------------------

/// The enrollment record of a machine identity (L1864).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Record {
    /// The provisioning number; 0 is an identity with no record.
    number: u8,
    enabled: bool,
    certified: Option<Key>,
    contested: bool,
    /// Nothing has been issued under a new secret's number: set by `FirstByNumber` alone.
    fresh: bool,
}

/// Half of a run's time is spent on hashes, and most runs have one machine or two: a record or a
/// machine that a run does not have, which has no number and never changes, costs a byte.
impl Hash for Record {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let Self {
            number,
            enabled,
            certified,
            contested,
            fresh,
        } = self;
        number.hash(h);
        if *number != 0 {
            (enabled, certified, contested, fresh).hash(h);
        }
    }
}

/// A rotation order (L1927).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
struct Order {
    names: Option<u8>,
    withdrawn: bool,
    /// The old key and the new of the rotation that used it.
    used: Option<(Key, Key)>,
}

/// What waits for the floor to be forced up (L1848): the issuer first issues at the newest epoch to
/// every machine in reach, for an opening deadline at most.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Held {
    /// The revocation that an operator asked for.
    Revocation(Cred),
    /// The key rotation that this machine asks for.
    Rotation(u8),
}

/// What an operator brings to a machine, out of band (L1856, L1866).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Given {
    Provisioning,
    /// A new secret, and whether the record holds a certified key.
    NewSecret {
        certified: bool,
    },
}

/// What the issuer holds: durable, but for a fault that answers before it stores.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Issuer {
    /// The newest epoch: the one it issues at.
    epoch: u8,
    floor: Floor,
    /// The epoch was advanced early for this floor (L1850).
    early: bool,
    rec: [Record; MACHINES],
    orders: [Order; 2],
    /// Every key that it has certified, for any record, as its digest (L1864, L1594).
    certified: u32,
    issued: Creds,
}

/// A request to the issuer, without the binding of its connection, which [`Late::own`] holds.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Request {
    Enroll {
        number: u8,
        key: Key,
    },
    Rotate {
        number: u8,
        old: Key,
        new: Key,
        order: u8,
    },
    /// Over a secure channel under `under`.
    Renew {
        under: Cred,
        over: Key,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Answer {
    issued: Cred,
    floor: Floor,
}

/// A machine's connection to the issuer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Conn {
    None,
    Asked(Request),
    Answered(Answer),
}

/// A renewal that a machine asks for on a channel under its credential, while the request of its
/// rotation has a connection of its own (L1929).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Beside {
    under: Cred,
    /// The answer that is on its way: the credential, and the sequence of the floor beside it.
    answer: Option<(Cred, u8)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Machine {
    /// The provisioning number of the secret that it holds.
    number: u8,
    /// Its key pair, and beside it the new pair of a rotation that it asks for, with the order.
    key: Option<Key>,
    next: Option<(Key, u8)>,
    made: u8,
    cred: Option<Cred>,
    floor: Option<Floor>,
    /// Its connection, its reach and, under the faults that use them, two flags in memory.
    conn: Conn,
    beside: Option<Beside>,
    away: bool,
    torn: bool,
    asked: bool,
    /// The highest sequence that it met, that it has lost its key pair, and that it has renewed
    /// since it learned of its order: for the checks alone.
    top: u8,
    lost: bool,
    renewed: bool,
}

impl Hash for Machine {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let Self {
            number,
            key,
            next,
            made,
            cred,
            floor,
            conn,
            beside,
            away,
            torn,
            asked,
            top,
            lost,
            renewed,
        } = self;
        number.hash(h);
        if *number != 0 {
            (key, next, made, cred, floor).hash(h);
            (conn, beside, away, torn, asked, top, lost, renewed).hash(h);
        }
    }
}

/// A request that the network holds back past the end of its connection at the machine, or
/// (`own` false) a recorded one that it replays on a connection of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Late {
    m: u8,
    request: Request,
    own: bool,
}

/// The second party as the end of a channel.
const IMPOSTOR: u8 = MACHINES as u8;

/// A secure channel between two machines, or from the second party to a machine.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Channel {
    ends: [u8; 2],
    creds: [Option<Cred>; 2],
    /// The floor that travels with the opening message in flight, and to which end.
    opening: Option<(u8, Floor)>,
    open: [bool; 2],
    /// A record that has arrived at this end and is unread.
    unread: [bool; 2],
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct State {
    issuer: Issuer,
    /// What the issuer's disk holds where it differs, under a fault.
    disk: Option<Issuer>,
    /// Each statement the issuer gave out, in order: the network has them all.
    signed: Vec<Floor>,
    held: Option<Held>,
    /// Within the step that ends the wait alone: the machines in reach that did not ask, as bits.
    over: Option<u8>,
    given: [Option<Given>; MACHINES],
    machines: [Machine; MACHINES],
    late: Vec<Late>,
    channels: [Option<Channel>; 2],
    /// The credential of each peer that each machine names, under `InitiatorNamesPeer`; else empty.
    named: Vec<[Option<Cred>; MACHINES]>,
    /// The second party: the number of the secret it took of each machine, and the keys it holds.
    secrets: [u8; MACHINES],
    keys: u32,
    left: [u8; BUDGETS],
    // What the checks need, and no rule reads:
    /// Every credential given out.
    out: Creds,
    /// The certified key of each record, by what was given out.
    enrolled: [Option<Key>; MACHINES],
    /// Keys that a rotation replaced, and keys of a number that an exclusion ended.
    replaced: u32,
    dropped: u32,
    excluded: [bool; MACHINES],
    /// The second party holds the identity: it enrolled first, or rotated first. Or it had the
    /// machine's own key certified for another, so that this one may not enroll over it (L1880).
    taken: [bool; MACHINES],
    to_mark: [bool; MACHINES],
    /// The transition made on each order, and the orders that are spent, by use or withdrawal.
    made_on: [Option<(Key, Key)>; 2],
    spent: [bool; 2],
    broke: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    /// A machine asks the issuer for what its rules have it ask next.
    Ask(u8),
    /// It enrolls, though its floor accepts its credential.
    AskAnyway(u8),
    /// It asks for a renewal over a key other than its credential's.
    AskOther(u8),
    /// The issuer learns the request, judges it and answers.
    Judge(u8),
    /// The answer reaches the machine.
    Receive(u8),
    /// The connection ends without an answer; the request is lost, or held back.
    GiveUp(u8),
    HeldBack(u8),
    JudgeLate(u8),
    /// A machine renews over its old key while its rotation has no answer (L1929).
    AskBeside(u8),
    JudgeBeside(u8),
    ReceiveBeside(u8),
    LoseBeside(u8),
    /// The network records the request in flight, to replay it.
    Record(u8),
    /// The issuer tells the machine of an order, and the machine stores a new key pair.
    Learn(u8, u8),
    Advance,
    Rise(u8),
    Revoke(Cred),
    /// The wait for a forced rise ends (L1848), each machine in reach having asked but this one.
    WaitEnds(Option<u8>),
    Disable(u8),
    Provision(u8),
    /// A new secret (L1866): the record's number is raised. And what the machine is given, then or
    /// when it was provisioned again, reaches it.
    NewNumber(u8),
    SecretArrives(u8),
    Order(u8),
    Withdraw(u8),
    RetireSuite,
    Leave(u8),
    Return(u8),
    LoseKeyPair(u8),
    IssuerCrash,
    IssuerStores,
    MachineCrash(u8),
    InstallRest(u8),
    /// A statement signed earlier reaches the machine from any source.
    Meet(u8, u8),
    TakeSecret(u8),
    TakeKey(u8),
    PartyEnrolls(u8, Key),
    PartyRotates(u8, Key, Key, u8),
    PartyRenews(Cred),
    Opens(u8, u8),
    PartyOpens(Cred, u8),
    Accepts(u8),
    Completes(u8),
    Sends(u8, u8),
    Acts(u8, u8),
    Closes(u8),
}

/// How the issuer judges a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict {
    Granted(Answer, How),
    /// Refused for its key: the refusal that sets the mark (L1910).
    Refused,
    /// The connection is closed, nothing is sent and nothing written.
    Silent,
    /// The issuer issues at the newest epoch first (L1848), and has not reached every machine that
    /// it waits for.
    Waits,
    /// Past the bounds of the run.
    Beyond,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum How {
    First,
    Enrolled,
    /// Enrolled again where no credential of the machine stood.
    Lapsed,
    Renewed,
    /// Rotated, with the number of credentials revoked, and whether the floor was forced up.
    Rotated(u32, bool),
    AlreadyRotated,
    /// The same, at a later epoch than the rotation's.
    AlreadyRotatedLater,
    NotRotated,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum By {
    Machine,
    /// The machine, by a request that the network held back for longer than it waits.
    Late,
    Party,
}

// ----- what a run must reach ---------------------------------------------------------------------

const W_FIRST: u64 = 1;
const W_REPEATED: u64 = 1 << 1;
const W_LAPSED: u64 = 1 << 2;
const W_RENEWED: u64 = 1 << 3;
const W_ROTATED_ONE: u64 = 1 << 4;
const W_ROTATED_TWO: u64 = 1 << 5;
const W_ALREADY: u64 = 1 << 6;
const W_ALREADY_LATER: u64 = 1 << 7;
const W_NOT_ROTATED: u64 = 1 << 8;
const W_FORCED: u64 = 1 << 9;
const W_FORCED_ROTATION: u64 = 1 << 10;
const W_EARLY: u64 = 1 << 11;
const W_WAITED: u64 = 1 << 12;
const W_SECRET_BESIDE: u64 = 1 << 13;
const W_SECRET_LAPSE: u64 = 1 << 14;
const W_WINDOW: u64 = 1 << 15;
const W_AGAIN: u64 = 1 << 16;
const W_PARTY_ROTATED: u64 = 1 << 17;
const W_MACHINE_SECOND: u64 = 1 << 18;
const W_REPLACED_REFUSED: u64 = 1 << 19;
const W_OTHER_REFUSED: u64 = 1 << 20;
const W_REPLAY: u64 = 1 << 21;
const W_OWN_CLOSED: u64 = 1 << 22;
const W_PEER_CLOSED: u64 = 1 << 23;
const W_UNREAD: u64 = 1 << 24;
const W_OLD_FLOOR: u64 = 1 << 25;
const W_ACTED: u64 = 1 << 26;
const W_LOST_PAIR: u64 = 1 << 27;
const W_DISABLED_REFUSED: u64 = 1 << 28;
const W_RETIRED: u64 = 1 << 29;
const W_THREE: u64 = 1 << 30;
const W_NEW_RENEWAL: u64 = 1 << 31;
const W_NEW_LAPSE: u64 = 1 << 32;
const W_NEW_ALREADY: u64 = 1 << 33;
const W_NEW_ROTATED: u64 = 1 << 34;
const W_BETWEEN: u64 = 1 << 35;
const W_OLD_NUMBER: u64 = 1 << 36;
const W_OLD_SECRET: u64 = 1 << 37;
const W_NEW_FIRST: u64 = 1 << 38;
const W_LATE_MARK: u64 = 1 << 39;
const W_KEY_ELSEWHERE: u64 = 1 << 40;
const W_CERTIFIED_REFUSED: u64 = 1 << 41;
const W_LEFT_OUT: u64 = 1 << 42;
const W_REFUSED_ENROLLS: u64 = 1 << 43;
const W_ROTATED_NONE: u64 = 1 << 44;
const W_LATE_SECRET: u64 = 1 << 45;
const W_PASSED_SECRET: u64 = 1 << 46;
const W_PASSED_QUIET: u64 = 1 << 47;
const W_MEANWHILE: u64 = 1 << 48;
const W_MEANWHILE_SECRET: u64 = 1 << 49;
const W_MEANWHILE_REVOKED: u64 = 1 << 50;
const W_MEANWHILE_LATE: u64 = 1 << 51;
const W_MEANWHILE_CROSSED: u64 = 1 << 52;
const W_DISCARDED: u64 = 1 << 53;
const W_NEW_WINDOW: u64 = 1 << 54;
const W_OUTLIVED: u64 = 1 << 55;
const W_ROTATED_THREE: u64 = 1 << 56;
const W_BOTH_WAITED: u64 = 1 << 57;
const W_BOTH_ROTATED: u64 = 1 << 58;
const W_BOTH_RENEWED: u64 = 1 << 59;

const WITNESSES: [(u64, &str); 60] = [
    (W_FIRST, "a first enrollment"),
    (
        W_REPEATED,
        "a repeated enrollment answered with the credential that stands",
    ),
    (
        W_LAPSED,
        "a machine that missed a rotation enrolls again by itself",
    ),
    (W_RENEWED, "a renewal"),
    (W_ROTATED_ONE, "a key rotation that lists one credential"),
    (W_ROTATED_TWO, "a key rotation that lists two"),
    (W_ALREADY, "a repeated rotation answered as made"),
    (
        W_ALREADY_LATER,
        "a repeated rotation answered at a later epoch than its own",
    ),
    (
        W_NOT_ROTATED,
        "a rotation request answered over the old key",
    ),
    (W_FORCED, "a forced rise by a revocation"),
    (W_FORCED_ROTATION, "a forced rise by a key rotation"),
    (W_EARLY, "an early advance"),
    (
        W_WAITED,
        "a request that waits for the issue at the newest epoch",
    ),
    (
        W_SECRET_BESIDE,
        "a secret alone refused beside a credential that stands",
    ),
    (W_SECRET_LAPSE, "a secret alone refused at a lapse"),
    (
        W_WINDOW,
        "a second party granted before the first enrollment",
    ),
    (W_AGAIN, "a machine provisioned again enrolls"),
    (W_PARTY_ROTATED, "a holder of key and secret rotates first"),
    (
        W_MACHINE_SECOND,
        "the machine refused after it, with the mark",
    ),
    (W_REPLACED_REFUSED, "a replaced key refused"),
    (W_OTHER_REFUSED, "a renewal over another key refused"),
    (W_REPLAY, "a replayed request refused for its binding"),
    (
        W_OWN_CLOSED,
        "a channel closed on the machine's own credential alone",
    ),
    (W_PEER_CLOSED, "a channel closed on the peer's credential"),
    (W_UNREAD, "an unread record dropped with its channel"),
    (
        W_OLD_FLOOR,
        "a revoked credential accepted under an old floor",
    ),
    (W_ACTED, "a record acted on"),
    (W_LOST_PAIR, "a lost key pair refused over a new key"),
    (
        W_DISABLED_REFUSED,
        "a request refused for a disabled record",
    ),
    (W_RETIRED, "a suite retired at a machine"),
    (W_THREE, "three credentials of a machine that stand at once"),
    (W_NEW_RENEWAL, "a renewal under a new number"),
    (W_NEW_LAPSE, "a lapse ended under a new secret"),
    (
        W_NEW_ALREADY,
        "a repeated rotation answered as made, under a new secret",
    ),
    (W_NEW_ROTATED, "a key rotation made under a new secret"),
    (W_BETWEEN, "a new secret between a rotation and its answer"),
    (
        W_OLD_NUMBER,
        "a machine's request under its old number refused",
    ),
    (W_OLD_SECRET, "an old secret refused after a new one"),
    (W_NEW_FIRST, "a first enrollment under a new secret"),
    (
        W_LATE_MARK,
        "the mark set by a late request over a replaced key",
    ),
    (
        W_KEY_ELSEWHERE,
        "a machine's key certified for another before it enrolls",
    ),
    (
        W_CERTIFIED_REFUSED,
        "a first enrollment refused over a key that was certified before",
    ),
    (
        W_LEFT_OUT,
        "a statement installed that lists a revocation of an earlier epoch no more",
    ),
    (
        W_REFUSED_ENROLLS,
        "a machine with an old floor enrolls because the issuer refuses its opening",
    ),
    (
        W_ROTATED_NONE,
        "a key rotation at a lapse, which lists none",
    ),
    (
        W_LATE_SECRET,
        "a machine refused at a rise while it waits for its new secret",
    ),
    (
        W_PASSED_SECRET,
        "a forced rise that passes a machine in reach without its new secret",
    ),
    (
        W_PASSED_QUIET,
        "a forced rise that passes a machine in reach that did not ask",
    ),
    (W_MEANWHILE, "a renewal while a rotation waits"),
    (
        W_MEANWHILE_SECRET,
        "a renewal while a rotation waits for a new secret",
    ),
    (
        W_MEANWHILE_REVOKED,
        "a key rotation that revokes what was renewed while it waited",
    ),
    (
        W_MEANWHILE_LATE,
        "the same, by a request that the network held back",
    ),
    (
        W_MEANWHILE_CROSSED,
        "a key rotation made while the answer of a renewal is under way",
    ),
    (
        W_DISCARDED,
        "a key pair of an earlier provisioning discarded on a new secret",
    ),
    (
        W_NEW_WINDOW,
        "a second party granted before the first enrollment, on a new secret",
    ),
    (
        W_OUTLIVED,
        "a key rotation on an order from before a provisioning again",
    ),
    (W_ROTATED_THREE, "a key rotation that lists three"),
    (
        W_BOTH_WAITED,
        "two key rotations that both wait for the same rise",
    ),
    (W_BOTH_ROTATED, "the key rotations of two machines made"),
    (
        W_BOTH_RENEWED,
        "two that both wait for it, each machine having renewed meanwhile",
    ),
];

struct Trust {
    cfg: Config,
    /// The witnesses reached, over the whole run.
    seen: Arc<AtomicU64>,
}

impl Trust {
    fn new(cfg: Config) -> Self {
        Self {
            cfg,
            seen: Arc::new(AtomicU64::new(0)),
        }
    }

    fn saw(&self, witness: u64) {
        self.seen.fetch_or(witness, Ordering::Relaxed);
    }

    fn spend(s: &mut State, budget: usize) -> bool {
        let left = &mut s.left[budget];
        if *left == 0 {
            return false;
        }
        *left -= 1;
        true
    }

    // ----- the issuer ----------------------------------------------------------------------------

    /// The credentials of a machine that stand at the issuer's floor.
    fn standing(issuer: &Issuer, m: usize) -> Creds {
        let mine = |c: Cred| c.machine() == m;
        issuer.issued.only(|c| mine(c) && !issuer.floor.refuses(c))
    }

    fn unused(&self, order: &Order) -> bool {
        !order.withdrawn && (order.used.is_none() || self.cfg.is(Fault::OrderUsedTwice))
    }

    /// Whether the issuer has certified the key before, for this machine or another, by the
    /// digests that it keeps (L1864, L1880, L1932).
    fn certified_before(&self, i: &Issuer, key: Key) -> bool {
        let kept = i.certified & key.bit() != 0;
        kept || matches!(self.cfg.fault, Fault::KeysForgotten { .. })
            && (i.rec.iter().any(|r| r.certified == Some(key))
                || i.issued.over(key).iter().any(|c| !i.floor.refuses(c)))
    }

    /// The record's certified key becomes this one, and the issuer keeps its digest (L1920).
    fn certify(&self, i: &mut Issuer, m: usize, key: Key) {
        if !matches!(self.cfg.fault, Fault::KeysForgotten { .. }) {
            i.certified |= key.bit();
        }
        i.rec[m].certified = Some(key);
    }

    /// Issues, at the newest epoch, a credential over the key, or gives the same one again
    /// (L1883, L1934), and checks what no issue may do.
    fn issue(&self, s: &mut State, m: usize, key: Key) -> Cred {
        let c = Cred::new(s.issuer.epoch, m, key);
        if s.replaced & key.bit() != 0 {
            s.broke |= P2;
        }
        if s.out.over(key).iter().any(|c| c.machine() != m) {
            s.broke |= P2C;
        }
        if s.dropped & key.bit() != 0 {
            s.broke |= P2B;
        }
        if s.excluded[m] {
            s.broke |= P10;
        }
        if s.issuer.floor.refuses(c) {
            s.broke |= P14;
        }
        s.issuer.issued = s.issuer.issued.and(Creds::one(c));
        s.out = s.out.and(Creds::one(c));
        s.enrolled[m] = s.issuer.rec[m].certified;
        s.issuer.rec[m].fresh = false;
        c
    }

    /// Signs the statement of the next sequence, and advances the epoch early where that lists
    /// half of the bound (L1846, L1848, L1850). False where it would pass the bounds of the run.
    fn sign(&self, s: &mut State, epoch: u8, add: Creds, retire: bool, probe: bool) -> bool {
        let old = s.issuer.floor;
        let mut revoked = old.revoked.and(add).at_or_above(epoch);
        if matches!(self.cfg.fault, Fault::Withdraws { rise, .. } if rise == (epoch > old.epoch)) {
            revoked = add.at_or_above(epoch);
        }
        let carried = !matches!(self.cfg.fault, Fault::SuiteDropped { .. });
        let new = Floor {
            seq: old.seq + 1,
            epoch,
            revoked,
            retired: retire || (old.retired && carried),
        };
        if new.seq > self.cfg.seqs && !probe {
            return false;
        }
        if revoked.len() > u32::from(self.cfg.bound) {
            s.broke |= P12;
        }
        let i = &mut s.issuer;
        if epoch > old.epoch {
            i.early = false;
            if self.cfg.is(Fault::UsedOrdersForgotten) {
                for order in i.orders.iter_mut().filter(|o| o.used.is_some()) {
                    order.used = None;
                    order.withdrawn = true;
                }
            }
        }
        i.floor = new;
        s.signed.push(new);
        if revoked.len() * 2 >= u32::from(self.cfg.bound) && !i.early {
            if !(self.cfg.is(Fault::NoAdvanceAhead) && i.epoch > epoch) {
                if i.epoch < self.cfg.epochs {
                    i.epoch += 1;
                } else if !probe {
                    return false;
                }
                if !probe {
                    self.saw(W_EARLY);
                }
            }
            i.early = true;
        }
        true
    }

    /// The machines in reach, but these, that hold a credential that stands and none of `epoch` or
    /// later, where the issuer would renew it. A rotation period gives each of them the time for it
    /// (L1846), and a forced rise waits for them, for an opening deadline (L1848).
    fn unreached<'a>(
        &'a self,
        s: &'a State,
        epoch: u8,
        but: [Option<usize>; 2],
    ) -> impl Iterator<Item = usize> + 'a {
        (0..self.cfg.machines).filter(move |m| {
            let mach = &s.machines[*m];
            let stale = |c: Cred| !s.issuer.floor.refuses(c) && c.epoch() < epoch;
            !but.contains(&Some(*m))
                && !mach.away
                && mach
                    .cred
                    .is_some_and(|c| stale(c) && self.renews(&s.issuer, *m, c))
        })
    }

    /// The machine asks for a key rotation with a secret that the issuer takes no more (L1866).
    fn waits_for_a_secret(s: &State, m: usize) -> bool {
        s.machines[m].next.is_some() && s.machines[m].number != s.issuer.rec[m].number
    }

    /// The issuer has the machine's request, for a key rotation, and answers it only after the rise
    /// that it waits for itself.
    fn asks_in_vain(&self, s: &State, m: usize) -> bool {
        let Conn::Asked(request) = s.machines[m].conn else {
            return false;
        };
        let verdict = self.judge(&mut s.clone(), m, request, By::Machine, true, false);
        verdict == Verdict::Waits
    }

    /// Whether the issuer grants a renewal over the key of this credential (L1892, L1916, L1921).
    fn renews(&self, i: &Issuer, m: usize, under: Cred) -> bool {
        i.rec[m].enabled
            && !(self.cfg.is(Fault::MarkRefuses) && i.rec[m].contested)
            && (!i.floor.refuses(under) || self.cfg.is(Fault::RenewalUnderARefused))
            && i.rec[m].certified == Some(under.key())
    }

    /// (13): each machine in reach whose credential stood and that the new floor refuses, but one
    /// that a forced rise passes because it did not ask in time (L1848, L3089), and one whose new
    /// secret took longer than a period (L1866).
    fn check_rise(&self, s: &mut State, epoch: u8, but: [Option<usize>; 2], forced: bool) {
        for m in (0..self.cfg.machines).filter(|m| !but.contains(&Some(*m))) {
            let mach = &s.machines[m];
            let refused = mach
                .cred
                .is_some_and(|c| !s.issuer.floor.refuses(c) && c.epoch() < epoch);
            if mach.away || !s.issuer.rec[m].enabled || !refused {
                continue;
            }
            let no_secret = Self::waits_for_a_secret(s, m);
            if forced && s.over.is_some_and(|silent| silent >> m & 1 != 0) {
                self.saw(if no_secret {
                    W_PASSED_SECRET
                } else {
                    W_PASSED_QUIET
                });
            } else if !forced && self.cfg.late_secret && no_secret {
                self.saw(W_LATE_SECRET);
            } else {
                s.broke |= P13;
            }
        }
    }

    /// The machines that a forced rise does not wait for: the one whose request needs it, and the
    /// one whose revocation does.
    fn not_waited_for(s: &State, but: usize) -> [Option<usize>; 2] {
        let revoked = match s.held {
            Some(Held::Revocation(c)) => Some(c.machine()),
            _ => None,
        };
        [Some(but), revoked]
    }

    /// The rise that a statement with these revocations needs: none, or the forced one to the
    /// newest epoch (L1848). `None` where the issuer has first to issue at that epoch.
    fn rise_for(&self, s: &mut State, add: Creds, but: usize, probe: bool) -> Option<u8> {
        let floor = s.issuer.floor;
        if floor.revoked.and(add).len() <= u32::from(self.cfg.bound) {
            return Some(floor.epoch);
        }
        let newest = s.issuer.epoch;
        if probe {
            return Some(newest);
        }
        let but = Self::not_waited_for(s, but);
        let over = s.over.is_some() && !self.cfg.is(Fault::WaitsWithoutEnd);
        if !over
            && !self.cfg.is(Fault::ForcedAtOnce)
            && self.unreached(s, newest, but).next().is_some()
        {
            return None;
        }
        self.check_rise(s, newest, but, true);
        Some(newest)
    }

    /// The machines in reach that have not asked as the opening deadline passes, as bits, or `None`
    /// where it has not passed yet: each machine asks within it for what its rules have it ask, and
    /// is answered, but for `quiet`, and for one that does not renew meanwhile and whose secret the
    /// issuer takes no more or whose rotation waits for the same rise.
    fn silent_at_the_deadline(&self, s: &State, quiet: Option<u8>) -> Option<u8> {
        let but = match s.held? {
            Held::Revocation(c) => c.machine(),
            Held::Rotation(m) => usize::from(m),
        };
        let mut silent = 0;
        for m in self.unreached(s, s.issuer.epoch, [Some(but), None]) {
            let is_quiet = quiet == Some(m as u8) && s.machines[m].conn == Conn::None;
            if is_quiet || !self.cfg.steady && Self::waits_for_a_secret(s, m) {
                silent |= 1 << m;
            } else if self.cfg.steady || !self.asks_in_vain(s, m) {
                return None;
            }
        }
        (quiet.is_none_or(|m| silent >> m & 1 != 0)).then_some(silent)
    }

    /// The operator's revocation of a credential, with the exclusion of its machine (L1892): signed
    /// (or, `false`, past the bounds of the run), or `None` where it waits for a forced rise.
    fn revoke(&self, s: &mut State, c: Cred) -> Option<bool> {
        let m = c.machine();
        // A rise since it was asked for may have passed the credential: no statement lists it.
        let fallen = s.issuer.floor.refuses(c);
        let mut signed = true;
        if !fallen {
            let epoch = self.rise_for(s, Creds::one(c), m, false)?;
            if epoch > s.issuer.floor.epoch {
                self.saw(W_FORCED);
            }
            signed = self.sign(s, epoch, Creds::one(c), false, false);
        }
        if !self.cfg.is(Fault::ExclusionLeavesEnabled) {
            s.issuer.rec[m].enabled = false;
        }
        s.excluded[m] = true;
        Some(signed)
    }

    /// The refusal of a request that names this key as the one the record should hold. It marks
    /// the record, by one of the three causes of L1910.
    fn refuse(&self, s: &mut State, m: usize, by: By, key: Key) -> Verdict {
        s.to_mark[m] = true;
        if !self.cfg.is(Fault::NoMark) {
            s.issuer.rec[m].contested = true;
        }
        if by == By::Party || s.taken[m] || s.machines[m].lost {
            return Verdict::Refused;
        }
        if by == By::Late && s.replaced & key.bit() != 0 {
            self.saw(W_LATE_MARK);
        } else {
            s.broke |= P9B;
        }
        Verdict::Refused
    }

    /// The issuer's judgement of a request that arrived on its own connection (L1875–L1881,
    /// L1916, L1930–L1937; R9.5, R9.6). `code`: its code verifies under the secret of the number
    /// that it names. Its signatures verify: only a holder of the private keys makes one. `probe`:
    /// a judgement asked for by a check, which waits for nothing and has no bounds.
    fn judge(
        &self,
        s: &mut State,
        m: usize,
        request: Request,
        by: By,
        code: bool,
        probe: bool,
    ) -> Verdict {
        let cfg = &self.cfg;
        let rec = s.issuer.rec[m];
        let number = match request {
            Request::Enroll { number, .. } | Request::Rotate { number, .. } => number,
            Request::Renew { .. } => rec.number,
        };
        if !rec.enabled || (number != rec.number && !cfg.is(Fault::AnyNumber)) {
            if !probe && !rec.enabled {
                self.saw(W_DISABLED_REFUSED);
            }
            return Verdict::Silent;
        }
        if cfg.is(Fault::MarkRefuses) && rec.contested {
            return Verdict::Silent;
        }
        let answer = |s: &State, issued| Answer {
            issued,
            floor: s.issuer.floor,
        };
        match request {
            Request::Enroll { key, .. } => {
                if !code && !cfg.is(Fault::NoCode) {
                    return Verdict::Silent;
                }
                let standing = Self::standing(&s.issuer, m);
                let other_key = match rec.certified {
                    Some(c) => c != key && !cfg.is(Fault::SkipCertifiedKey) && !rec.fresh,
                    None => {
                        !cfg.is(Fault::FirstOverAnyKey) && self.certified_before(&s.issuer, key)
                    }
                };
                let other_holder = !standing.is_empty()
                    && standing.over(key).is_empty()
                    && !matches!(cfg.fault, Fault::SkipOneHolder { .. });
                if other_key || other_holder {
                    if rec.certified.is_none() && !probe {
                        self.saw(W_CERTIFIED_REFUSED);
                    }
                    return self.refuse(s, m, by, key);
                }
                if s.issuer.floor.refuses(Cred::new(s.issuer.epoch, m, key)) {
                    return Verdict::Silent;
                }
                self.certify(&mut s.issuer, m, key);
                let issued = self.issue(s, m, key);
                let how = match rec.certified {
                    None => How::First,
                    Some(_) if standing.is_empty() => How::Lapsed,
                    Some(_) => How::Enrolled,
                };
                Verdict::Granted(answer(s, issued), how)
            }
            Request::Rotate {
                old, new, order, ..
            } => {
                if !code && !cfg.is(Fault::NoCode) {
                    return Verdict::Silent;
                }
                let o = usize::from(order);
                let on_record = s.issuer.orders[o];
                let repeats = s.made_on[o] == Some((old, new)) && s.enrolled[m] == Some(new);
                let verdict = if on_record.used == Some((old, new))
                    && on_record.names == Some(m as u8)
                    && rec.certified == Some(new)
                    && !cfg.is(Fault::RepeatRefused)
                {
                    let at = s.out.of(m).over(new).iter().map(Cred::epoch).min();
                    let issued = self.issue(s, m, new);
                    let how = if at < Some(issued.epoch()) {
                        How::AlreadyRotatedLater
                    } else {
                        How::AlreadyRotated
                    };
                    Verdict::Granted(answer(s, issued), how)
                } else if rec.certified == Some(old)
                    && (cfg.is(Fault::AnyOrder)
                        || (self.unused(&on_record) && on_record.names == Some(m as u8)))
                    && new != old
                    && (cfg.is(Fault::RotationToAnyKey) || !self.certified_before(&s.issuer, new))
                {
                    self.rotate(s, m, old, new, o, probe)
                } else if rec.certified == Some(old) {
                    let issued = self.issue(s, m, old);
                    Verdict::Granted(answer(s, issued), How::NotRotated)
                } else {
                    self.refuse(s, m, by, old)
                };
                if repeats {
                    let over_new =
                        matches!(verdict, Verdict::Granted(a, _) if a.issued.key() == new);
                    if !over_new {
                        s.broke |= P5;
                    }
                }
                verdict
            }
            Request::Renew { under, over } => {
                if !self.renews(&s.issuer, m, under) {
                    return Verdict::Silent;
                }
                if over != under.key() {
                    if !cfg.is(Fault::RenewalOverAnotherKey) {
                        if !probe {
                            self.saw(W_OTHER_REFUSED);
                        }
                        return Verdict::Silent;
                    }
                    self.certify(&mut s.issuer, m, over);
                }
                if s.issuer.floor.refuses(under) {
                    s.broke |= P14;
                }
                let issued = self.issue(s, m, over);
                Verdict::Granted(answer(s, issued), How::Renewed)
            }
        }
    }

    /// The one transition of a key rotation (L1937).
    fn rotate(
        &self,
        s: &mut State,
        m: usize,
        old: Key,
        new: Key,
        order: usize,
        probe: bool,
    ) -> Verdict {
        let mut revoke = Self::standing(&s.issuer, m);
        if self.cfg.is(Fault::RevokeCurrentOnly) {
            revoke = revoke.at_or_above(s.issuer.epoch);
        }
        let Some(epoch) = self.rise_for(s, revoke, m, probe) else {
            return Verdict::Waits;
        };
        let forced = epoch > s.issuer.floor.epoch;
        if s.spent[order] || s.issuer.orders[order].names != Some(m as u8) {
            s.broke |= P5;
        }
        let before = s.issuer;
        self.certify(&mut s.issuer, m, new);
        if self.cfg.is(Fault::KeysForgotten { but_replaced: true }) {
            s.issuer.certified |= old.bit();
        }
        s.replaced |= old.bit();
        s.issuer.orders[order].used = Some((old, new));
        if self.cfg.orders_first && s.dropped != 0 && !probe {
            self.saw(W_OUTLIVED);
        }
        let [one, two] = s.issuer.orders;
        if !probe && one.used.is_some() && two.used.is_some() && one.names != two.names {
            self.saw(W_BOTH_ROTATED);
        }
        let asks = |mach: &&Machine| matches!(mach.conn, Conn::Asked(Request::Rotate { .. }));
        let waiting = s.machines.iter().filter(asks);
        if !probe && forced && waiting.clone().count() == 2 {
            self.saw(W_BOTH_WAITED);
            if waiting.clone().all(|mach| mach.renewed) {
                self.saw(W_BOTH_RENEWED);
            }
        }
        s.made_on[order] = Some((old, new));
        s.spent[order] = true;
        let issued = self.issue(s, m, new);
        if !self.sign(s, epoch, revoke, false, probe) {
            return Verdict::Beyond;
        }
        if let Fault::TornTransition(part) = self.cfg.fault {
            // What is on the disk when the issuer stops within the transition: L3138's four.
            let whole = s.issuer;
            let mut half = before;
            match part {
                0 => {
                    half.floor = whole.floor;
                    half.epoch = whole.epoch;
                    half.early = whole.early;
                }
                1 => {
                    half = whole;
                    half.floor = before.floor;
                }
                2 => {
                    half = whole;
                    half.orders = before.orders;
                }
                _ => half.orders = whole.orders,
            }
            s.disk = Some(half);
        }
        let answer = Answer {
            issued,
            floor: s.issuer.floor,
        };
        Verdict::Granted(answer, How::Rotated(revoke.len(), forced))
    }

    /// Notes what a judgement showed.
    fn note(&self, s: &State, m: usize, request: Request, by: By, verdict: Verdict) {
        if self.cfg.left[MASTER] > 0 {
            self.note_new_secret(s, m, request, by, verdict);
        }
        match verdict {
            Verdict::Granted(a, how) => self.saw(match (how, by) {
                (How::First, By::Party) => W_WINDOW,
                (How::First, _) if s.dropped != 0 => W_AGAIN | W_FIRST,
                (How::First, _) => W_FIRST,
                (How::Enrolled, _) => W_REPEATED,
                (How::Lapsed, _) => W_LAPSED,
                (How::Renewed, By::Machine) if s.machines[m].next.is_some() => {
                    let no_secret = Self::waits_for_a_secret(s, m);
                    W_RENEWED | W_MEANWHILE | if no_secret { W_MEANWHILE_SECRET } else { 0 }
                }
                (How::Renewed, _) => W_RENEWED,
                (How::Rotated(n, forced), by) => {
                    let mut w = match n {
                        0 => W_ROTATED_NONE,
                        1 => W_ROTATED_ONE,
                        3 if !forced => W_ROTATED_THREE | W_ROTATED_TWO,
                        _ => W_ROTATED_TWO,
                    };
                    let mach = &s.machines[m];
                    if n > 0 && by != By::Party {
                        if mach.renewed && mach.cred.is_some_and(|c| s.issuer.floor.revoked.has(c))
                        {
                            w |= W_MEANWHILE_REVOKED;
                            if by == By::Late {
                                w |= W_MEANWHILE_LATE;
                            }
                        }
                        if mach.beside.is_some_and(|b| b.answer.is_some()) {
                            w |= W_MEANWHILE_CROSSED;
                        }
                    }
                    if forced {
                        w |= W_FORCED_ROTATION;
                    }
                    if a.issued.key().of_party() {
                        w |= W_PARTY_ROTATED;
                    }
                    w
                }
                (How::AlreadyRotated, _) => W_ALREADY,
                (How::AlreadyRotatedLater, _) => W_ALREADY_LATER,
                (How::NotRotated, _) => W_NOT_ROTATED,
            }),
            Verdict::Refused => {
                if by != By::Party {
                    if s.machines[m].lost {
                        self.saw(W_LOST_PAIR);
                    }
                    if s.taken[m] && s.made_on != [None, None] {
                        self.saw(W_MACHINE_SECOND);
                    }
                } else {
                    let stands = !Self::standing(&s.issuer, m).is_empty();
                    self.saw(if stands {
                        W_SECRET_BESIDE
                    } else {
                        W_SECRET_LAPSE
                    });
                    if let Request::Enroll { key, .. } | Request::Rotate { old: key, .. } = request
                        && s.replaced & key.bit() != 0
                    {
                        self.saw(W_REPLACED_REFUSED);
                    }
                }
            }
            Verdict::Waits => self.saw(W_WAITED),
            Verdict::Silent | Verdict::Beyond => {}
        }
    }

    /// The same, where the number of a record may be a new secret's.
    fn note_new_secret(&self, s: &State, m: usize, request: Request, by: By, verdict: Verdict) {
        let number = s.issuer.rec[m].number;
        match (verdict, request, by) {
            (Verdict::Granted(_, how), _, By::Machine | By::Late) if number > 1 => {
                self.saw(match how {
                    How::First => W_NEW_FIRST,
                    How::Renewed => W_NEW_RENEWAL,
                    How::Lapsed => W_NEW_LAPSE,
                    How::AlreadyRotated | How::AlreadyRotatedLater => W_NEW_ALREADY,
                    How::Rotated(..) => W_NEW_ROTATED,
                    How::Enrolled | How::NotRotated => 0,
                })
            }
            (Verdict::Granted(_, How::First), _, By::Party) if number > 1 && s.dropped == 0 => {
                self.saw(W_NEW_WINDOW)
            }
            (
                Verdict::Silent,
                Request::Enroll { number: n, .. } | Request::Rotate { number: n, .. },
                by,
            ) if n < number => self.saw(match by {
                By::Machine | By::Late => W_OLD_NUMBER,
                By::Party => W_OLD_SECRET,
            }),
            _ => {}
        }
    }

    // ----- a machine -----------------------------------------------------------------------------

    /// A machine generates a key pair, and stores it. None are left where a configuration has
    /// more events than [`OWN`] keys serve, which no check may take for a lockout.
    fn generate(&self, s: &mut State, m: usize, probe: bool) -> Option<Key> {
        let mach = &mut s.machines[m];
        if mach.made == OWN {
            assert!(
                !probe || self.cfg.is(Fault::ThirdKey),
                "the keys of a machine are spent: too many events in this configuration"
            );
            return None;
        }
        mach.made += 1;
        Some(Key(m as u8 * OWN + mach.made - 1))
    }

    /// Whether the machine holds a credential that its own floor accepts.
    fn accepted(mach: &Machine) -> bool {
        match (mach.cred, mach.floor) {
            (Some(c), Some(f)) => !f.refuses(c),
            _ => false,
        }
    }

    /// A floor statement reaches a machine (L1846): installed whole, ignored, or (false) refused.
    fn install(&self, s: &mut State, m: usize, new: Floor, probe: bool) -> bool {
        let cfg = &self.cfg;
        let mach = &mut s.machines[m];
        mach.top = mach.top.max(new.seq);
        if let Some(held) = mach.floor {
            let missing = held.revoked.minus(new.revoked);
            if let Fault::EpochFirst { equal_replaces } = cfg.fault {
                if new.epoch < held.epoch || (new.epoch == held.epoch && !equal_replaces) {
                    return true;
                }
            } else {
                if new.seq <= held.seq {
                    return true;
                }
                // What a machine can judge: it knows no epoch of a credential that a statement
                // lists, so an omission shows only where the epoch stands.
                let judged = !matches!(
                    cfg.fault,
                    Fault::Withdraws { judged: false, .. } | Fault::SuiteDropped { judged: false }
                );
                let stands = new.epoch == held.epoch || cfg.is(Fault::RefusesAnyOmission);
                let omits = stands && !missing.is_empty() || held.retired && !new.retired;
                if new.epoch < held.epoch || omits && judged {
                    return false;
                }
            }
            if new.epoch < held.epoch || !missing.at_or_above(new.epoch).is_empty() {
                s.broke |= P3;
            }
            if !missing.is_empty() && !probe {
                self.saw(W_LEFT_OUT);
            }
        }
        // Whether or not this machine met the statement that retired it (L2033).
        if !new.retired && s.signed.iter().any(|f| f.retired && f.seq < new.seq) {
            s.broke |= P3S;
        }
        if new.retired && !probe {
            self.saw(W_RETIRED);
        }
        let mach = &mut s.machines[m];
        let mut put = new;
        if cfg.is(Fault::InstallInTwoSteps) && !probe {
            // The sequence and the epoch first, and then the revocations.
            let held = mach.floor.map(|f| f.revoked).unwrap_or_default();
            put.revoked = put.revoked.both(held);
            mach.torn = put != new;
        }
        mach.floor = Some(put);
        // The channel of a renewal under way closes as any other does (L1976).
        if mach.beside.is_some_and(|b| put.refuses(b.under)) {
            mach.beside = None;
        }
        self.end_channels(s, m, probe);
        true
    }

    /// What a machine asks for next, by its rules; false where they have it ask nothing.
    fn ask(&self, s: &mut State, m: usize, probe: bool) -> bool {
        let cfg = &self.cfg;
        if let Some((next, order)) = s.machines[m].next {
            // A machine that asked for a rotation asks for it again, and does not enroll (L1870).
            let mach = s.machines[m];
            if cfg.is(Fault::RefusalAsProof) && mach.cred.is_some() && !Self::accepted(&mach) {
                s.machines[m].conn = Conn::Asked(Request::Enroll {
                    number: mach.number,
                    key: next,
                });
                return true;
            }
            let Some(old) = mach.key else {
                return false;
            };
            let mut new = next;
            if cfg.is(Fault::ThirdKey) && mach.asked {
                let Some(third) = self.generate(s, m, probe) else {
                    return false;
                };
                new = third;
                s.machines[m].next = Some((third, order));
            }
            let mach = &mut s.machines[m];
            mach.asked = cfg.is(Fault::ThirdKey);
            if cfg.is(Fault::OldKeyDestroyed) {
                mach.key = None;
            }
            mach.conn = Conn::Asked(Request::Rotate {
                number: mach.number,
                old,
                new,
                order,
            });
            return true;
        }
        if let Some(c) = s.machines[m]
            .cred
            .filter(|_| Self::accepted(&s.machines[m]))
        {
            // It opens a secure channel to the issuer under its credential.
            let newest = s.issuer.floor;
            if !newest.refuses(c) {
                // The issuer's opening carries its floor, and a renewal is asked for on it.
                if !self.install(s, m, newest, probe) {
                    return false;
                }
                if s.issuer.epoch > c.epoch() {
                    s.machines[m].conn = Conn::Asked(Request::Renew {
                        under: c,
                        over: c.key(),
                    });
                }
                return true;
            }
            // The issuer refuses it and sends nothing (L1971): the machine keeps its old floor,
            // and learns from the enrollment that its credential has fallen (L1868).
            if cfg.is(Fault::WaitsWhereRefused) {
                return false;
            }
            if !probe {
                self.saw(W_REFUSED_ENROLLS);
            }
        }
        if s.machines[m].key.is_none() {
            let Some(key) = self.generate(s, m, probe) else {
                return false;
            };
            s.machines[m].key = Some(key);
        }
        let mach = &mut s.machines[m];
        mach.conn = Conn::Asked(Request::Enroll {
            number: mach.number,
            key: mach.key.expect("a key pair"),
        });
        true
    }

    /// The issuer's answer reaches the machine: the floor, then the credential, and after a
    /// rotation the end of one of the two key pairs (L1873, L1938; R9.5, R9.6).
    fn receive(&self, s: &mut State, m: usize, answer: Answer, probe: bool) {
        s.machines[m].conn = Conn::None;
        if !self.install(s, m, answer.floor, probe) {
            return;
        }
        let mach = &mut s.machines[m];
        let c = answer.issued;
        if mach.floor.is_none_or(|f| f.refuses(c)) {
            return;
        }
        match mach.next {
            Some((next, _)) if c.key() == next => {
                mach.key = Some(next);
                mach.next = None;
            }
            // Under `RenewalOverAnotherKey` the answer is over the key that the renewal named.
            _ => {
                mach.key = Some(c.key());
                mach.next = None;
            }
        }
        mach.asked = false;
        mach.renewed = false;
        mach.cred = Some(c);
    }

    /// The machine opens a channel to the issuer under its credential, and asks for a renewal over
    /// its old key on it, while its rotation has no answer (L1929). A refusal of the opening tells
    /// it nothing.
    fn ask_beside(&self, s: &mut State, m: usize) -> bool {
        let Some(under) = s.machines[m].cred else {
            return false;
        };
        let newest = s.issuer.floor;
        if newest.refuses(under) || !self.install(s, m, newest, false) {
            return false;
        }
        s.machines[m].beside = Some(Beside {
            under,
            answer: None,
        });
        if self.cfg.beside == Meanwhile::InOneStep {
            self.judge_beside(s, m);
            self.receive_beside(s, m);
        }
        true
    }

    fn judge_beside(&self, s: &mut State, m: usize) {
        let Some(Beside { under, .. }) = s.machines[m].beside else {
            return;
        };
        let request = Request::Renew {
            under,
            over: under.key(),
        };
        let verdict = self.judge(s, m, request, By::Machine, true, false);
        self.note(s, m, request, By::Machine, verdict);
        s.machines[m].beside = match verdict {
            Verdict::Granted(a, _) => Some(Beside {
                under,
                answer: Some((a.issued, a.floor.seq)),
            }),
            _ => None,
        };
    }

    /// The answer to it: the machine keeps both key pairs and the order (L1929).
    fn receive_beside(&self, s: &mut State, m: usize) {
        let answer = s.machines[m].beside.take().and_then(|b| b.answer);
        let floor = answer.and_then(|(_, seq)| s.signed.iter().find(|f| f.seq == seq).copied());
        let (Some((issued, _)), Some(floor)) = (answer, floor) else {
            return;
        };
        if !self.install(s, m, floor, false) {
            return;
        }
        let mach = &mut s.machines[m];
        if mach.floor.is_none_or(|f| f.refuses(issued)) {
            return;
        }
        mach.cred = Some(issued);
        mach.renewed = mach.next.is_some();
        if self.cfg.is(Fault::RenewalEndsRotation) {
            mach.next = None;
        }
    }

    /// The issuer judges what the machine has asked for on its connection. False past the bounds of
    /// the run, `None` where the request waits for a forced rise.
    fn judge_asked(&self, s: &mut State, m: usize) -> Option<bool> {
        let Conn::Asked(request) = s.machines[m].conn else {
            return Some(false);
        };
        let verdict = self.judge(s, m, request, By::Machine, true, false);
        self.note(s, m, request, By::Machine, verdict);
        match verdict {
            Verdict::Granted(a, _) if self.cfg.swift => self.receive(s, m, a, false),
            Verdict::Granted(a, _) => s.machines[m].conn = Conn::Answered(a),
            Verdict::Refused | Verdict::Silent => s.machines[m].conn = Conn::None,
            Verdict::Waits => return None,
            Verdict::Beyond => return Some(false),
        }
        Some(true)
    }

    /// What an operator brings reaches the machine. With a provisioning, and with a new secret for
    /// a record that holds no certified key, it discards any key pair that it holds, and its next
    /// enrollment is its first (L1862, L1866).
    fn take_in(&self, s: &mut State, m: usize) -> bool {
        let Some(given) = s.given[m].take() else {
            return false;
        };
        let rec = &s.issuer.rec[m];
        let mach = &mut s.machines[m];
        mach.number = rec.number;
        let discards = match (given, self.cfg.fault) {
            (Given::Provisioning, _) => true,
            (_, Fault::NewSecretBlind { keeps }) => !keeps,
            (Given::NewSecret { certified }, _) => !certified,
        };
        if discards {
            if given != Given::Provisioning
                && mach.key.is_some_and(|k| s.issuer.certified & k.bit() != 0)
            {
                self.saw(W_DISCARDED);
            }
            mach.conn = Conn::None;
            mach.beside = None;
            mach.cred = None;
            mach.lost = false;
            mach.renewed = false;
            if !(self.cfg.is(Fault::PendingKept) && mach.next.is_some()) {
                mach.key = None;
                mach.next = None;
            }
        } else if mach.next.is_some_and(|(k, _)| rec.certified == Some(k)) {
            self.saw(W_BETWEEN);
        }
        true
    }

    // ----- channels ------------------------------------------------------------------------------

    /// After an installation, the machine checks both credentials of each channel that it has
    /// open, and closes those of which its floor refuses either (L1976).
    fn end_channels(&self, s: &mut State, m: usize, probe: bool) {
        let mach = s.machines[m];
        let Some(floor) = mach.floor else {
            return;
        };
        for ch in s.channels.iter_mut().flatten() {
            for side in 0..2 {
                if usize::from(ch.ends[side]) != m || !ch.open[side] {
                    continue;
                }
                let mut own = ch.creds[side];
                if self.cfg.is(Fault::OwnNewest) {
                    own = mach.cred;
                }
                let own = own.is_some_and(|c| floor.refuses(c));
                let peer = ch.creds[1 - side].is_some_and(|c| floor.refuses(c));
                if peer || (own && !self.cfg.is(Fault::OnlyThePeer)) {
                    ch.open[side] = false;
                    if !probe {
                        self.saw(if peer { W_PEER_CLOSED } else { W_OWN_CLOSED });
                        if ch.unread[side] {
                            self.saw(W_UNREAD);
                        }
                    }
                    if !self.cfg.is(Fault::UnreadKept) {
                        ch.unread[side] = false;
                    }
                }
            }
        }
    }

    /// The end `side` of a channel judges the other's opening message (L1971; R9.4): the floor
    /// that came with it first, and then the credential, under the floor it then holds.
    fn judge_opening(&self, s: &mut State, at: usize, side: usize, floor: Floor) -> bool {
        let ch = s.channels[at].expect("a channel");
        let m = usize::from(ch.ends[side]);
        if m == MACHINES {
            return true;
        }
        let (own, peer) = (ch.creds[side], ch.creds[1 - side]);
        let refused = |s: &State| {
            let f = s.machines[m].floor;
            [own, peer]
                .iter()
                .any(|c| f.is_none_or(|f| c.is_none_or(|c| f.refuses(c))))
        };
        if self.cfg.is(Fault::JudgedBeforeInstalled) {
            let ok = !refused(s);
            return self.install(s, m, floor, false) && ok;
        }
        self.install(s, m, floor, false) && !refused(s)
    }

    // ----- the checks that read a state ----------------------------------------------------------

    /// Whether the machine, left alone with an issuer that answers, comes to hold a credential
    /// that stands: its own rules run from this state (7).
    fn recovers(&self, s: &State, m: usize) -> bool {
        let served = |s: &State| {
            let mach = &s.machines[m];
            mach.next.is_none()
                && Self::accepted(mach)
                && mach.cred.is_some_and(|c| !s.issuer.floor.refuses(c))
        };
        if served(s) {
            return true;
        }
        let mut t = s.clone();
        t.machines[m].conn = Conn::None;
        t.machines[m].beside = None;
        for _ in 0..8 {
            if served(&t) {
                return true;
            }
            if !self.ask(&mut t, m, true) {
                return false;
            }
            if let Conn::Asked(request) = t.machines[m].conn {
                t.machines[m].conn = Conn::None;
                if let Verdict::Granted(a, _) =
                    self.judge(&mut t, m, request, By::Machine, true, true)
                {
                    self.receive(&mut t, m, a, true);
                }
            }
        }
        false
    }

    /// Whether a credential of the machine that stands keeps its first enrollment out, by the rule
    /// of one holder.
    fn held_out(&self, s: &State, m: usize) -> bool {
        let rec = &s.issuer.rec[m];
        let standing = Self::standing(&s.issuer, m);
        let mach = &s.machines[m];
        rec.enabled
            && rec.certified.is_none()
            && !standing.is_empty()
            && !mach.key.is_some_and(|k| !standing.over(k).is_empty())
    }

    /// Whether a state breaks the property, beyond what the steps to it broke.
    fn broken_here(&self, s: &State, bit: u32) -> bool {
        let i = &s.issuer;
        let mut machines = 0..self.cfg.machines;
        match bit {
            P1 => machines.any(|m| {
                let mine = |c: &Cred| c.machine() == m && !i.floor.refuses(*c);
                let mut keys = s.out.iter().filter(mine).map(Cred::key);
                let first = i.rec[m].certified.or_else(|| keys.next());
                keys.any(|k| Some(k) != first)
            }),
            P3C => machines.any(|m| {
                let mach = &s.machines[m];
                !mach.torn
                    && match mach.floor {
                        None => mach.top != 0,
                        Some(f) => f.seq != mach.top || !s.signed.contains(&f),
                    }
            }),
            P4 => {
                let last = s.signed.last().expect("the first statement");
                !s.out.within(i.issued)
                    || last.seq > i.floor.seq
                    || (last.seq == i.floor.seq && *last != i.floor)
                    || (0..2).any(|o| s.made_on[o].is_some() && i.orders[o].used != s.made_on[o])
            }
            P7 => machines.any(|m| {
                let rec = &i.rec[m];
                rec.enabled
                    && rec.number == s.machines[m].number
                    && !s.taken[m]
                    && !s.machines[m].lost
                    && !self.held_out(s, m)
                    && !self.recovers(s, m)
            }),
            P7R => machines.any(|m| self.held_out(s, m) && s.issuer.rec[m].number > 1),
            P8 => s.channels.iter().flatten().any(|ch| {
                (0..2).any(|side| {
                    let m = usize::from(ch.ends[side]);
                    m < MACHINES && ch.open[side] && Self::end_refused(s, ch, side)
                })
            }),
            P9A => machines.any(|m| s.to_mark[m] != i.rec[m].contested),
            P11 => self.torn_transition(i, s.dropped),
            P15 => machines.any(|m| {
                let stand = Self::standing(i, m).len();
                if stand == 3 {
                    self.saw(W_THREE);
                }
                stand > 3
            }),
            // Where the run may open a channel, and has none open: what an opening finds at the two
            // machines does not depend on the others.
            P16 => s.left[OPEN] > 0 && s.channels == [None; 2] && !self.all_open(s),
            _ => false,
        }
    }

    /// (16): whether each machine can open a channel to each other whose credential, like its own,
    /// the newer of their two floors accepts: at once, whatever it knows of the other (L1971).
    fn all_open(&self, s: &State) -> bool {
        let pairs =
            (0..self.cfg.machines).flat_map(|a| (0..self.cfg.machines).map(move |b| (a, b)));
        pairs.filter(|(a, b)| a != b).all(|(a, b)| {
            let (from, to) = (&s.machines[a], &s.machines[b]);
            let (Some(f), Some(g)) = (from.floor, to.floor) else {
                return true;
            };
            let newer = if f.seq > g.seq { f } else { g };
            if [from.cred, to.cred]
                .iter()
                .any(|c| c.is_none_or(|c| newer.refuses(c)))
            {
                return true;
            }
            let mut t = s.clone();
            t.channels = [None; 2];
            t.left[OPEN] = 1;
            self.channel_step(&mut t, Action::Opens(a as u8, b as u8))
                && self.channel_step(&mut t, Action::Accepts(0))
                && t.channels[0].is_some()
                && self.channel_step(&mut t, Action::Completes(0))
                && t.channels[0].is_some_and(|ch| ch.open == [true, true])
        })
    }

    /// Whether the floor of the machine at an end refuses either credential of the channel. The
    /// second party keeps no rule at its own end.
    fn end_refused(s: &State, ch: &Channel, side: usize) -> bool {
        let Some(mach) = s.machines.get(usize::from(ch.ends[side])) else {
            return false;
        };
        mach.floor
            .is_none_or(|f| ch.creds.iter().any(|c| c.is_some_and(|c| f.refuses(c))))
    }

    /// (11), of L3138: a revocation without the new key, a new key without the revocation, a
    /// credential over the new key with the order unused, or an order used with no new key.
    fn torn_transition(&self, i: &Issuer, dropped: u32) -> bool {
        let used = i.orders.iter().filter_map(|o| Some((o.names?, o.used?)));
        let olds = used.clone().fold(0, |set, (_, (old, _))| set | old.bit());
        // The keys certified that no record holds and that no provisioning ended: the replaced.
        let held = i.rec.iter().filter_map(|r| r.certified);
        let held = held.fold(dropped, |set, k| set | k.bit());
        olds & !held != i.certified & !held
            || used.clone().any(|(m, (old, new))| {
                let m = usize::from(m);
                let stands = dropped & old.bit() == 0 && !Self::standing(i, m).over(old).is_empty();
                stands || i.issued.over(new).is_empty()
            })
            || (0..self.cfg.machines).any(|m| {
                let rec = &i.rec[m];
                rec.enabled
                    && rec.certified.is_some_and(|k| {
                        (dropped | olds) & k.bit() == 0 && !i.floor.revoked.of(m).over(k).is_empty()
                    })
            })
    }

    fn breaks(&self, s: &State, bit: u32) -> bool {
        s.broke & bit != 0 || self.broken_here(s, bit)
    }

    // ----- the steps -----------------------------------------------------------------------------

    fn step(&self, s: &mut State, action: Action) -> bool {
        let cfg = &self.cfg;
        let before = s.issuer;
        let done = self.step_inner(s, action);
        // A rotation that waits is gone with its connection; a revocation stays asked for.
        if let Some(Held::Rotation(m)) = s.held
            && !matches!(
                s.machines[usize::from(m)].conn,
                Conn::Asked(Request::Rotate { .. })
            )
        {
            s.held = None;
        }
        if done
            && cfg.is(Fault::AnswerBeforeStore)
            && s.issuer != before
            && s.disk.is_none()
            && action != Action::IssuerCrash
        {
            s.disk = Some(before);
        }
        done
    }

    fn step_inner(&self, s: &mut State, action: Action) -> bool {
        let cfg = &self.cfg;
        match action {
            Action::Ask(m) => {
                let m = usize::from(m);
                let before = s.machines[m];
                if !self.ask(s, m, false) {
                    return false;
                }
                if cfg.swift && matches!(s.machines[m].conn, Conn::Asked(_)) {
                    match self.judge_asked(s, m) {
                        Some(true) => {}
                        Some(false) => return false,
                        None => s.held = s.held.or(Some(Held::Rotation(m as u8))),
                    }
                }
                s.machines[m] != before
            }
            Action::AskAnyway(m) => {
                let mach = &mut s.machines[usize::from(m)];
                mach.conn = Conn::Asked(Request::Enroll {
                    number: mach.number,
                    key: mach.key.expect("a key pair"),
                });
                true
            }
            Action::AskOther(m) => {
                let m = usize::from(m);
                let Some(under) = s.machines[m].cred else {
                    return false;
                };
                let Some(over) = self.generate(s, m, false) else {
                    return false;
                };
                s.machines[m].conn = Conn::Asked(Request::Renew { under, over });
                Self::spend(s, OTHER)
            }
            Action::Judge(m) => match self.judge_asked(s, usize::from(m)) {
                Some(done) => done,
                None if s.held.is_some() => false,
                None => {
                    s.held = Some(Held::Rotation(m));
                    true
                }
            },
            Action::Receive(m) => {
                let m = usize::from(m);
                let Conn::Answered(a) = s.machines[m].conn else {
                    return false;
                };
                self.receive(s, m, a, false);
                true
            }
            Action::GiveUp(m) => {
                s.machines[usize::from(m)].conn = Conn::None;
                true
            }
            Action::AskBeside(m) => self.ask_beside(s, usize::from(m)),
            Action::JudgeBeside(m) => {
                self.judge_beside(s, usize::from(m));
                true
            }
            Action::ReceiveBeside(m) => {
                self.receive_beside(s, usize::from(m));
                true
            }
            Action::LoseBeside(m) => s.machines[usize::from(m)].beside.take().is_some(),
            Action::HeldBack(m) | Action::Record(m) => {
                let own = matches!(action, Action::HeldBack(_));
                let Conn::Asked(request) = s.machines[usize::from(m)].conn else {
                    return false;
                };
                if own {
                    s.machines[usize::from(m)].conn = Conn::None;
                }
                s.late.push(Late { m, request, own });
                Self::spend(s, if own { LATE } else { REPLAY })
            }
            Action::JudgeLate(at) => {
                let late = s.late.remove(usize::from(at));
                if !late.own && !cfg.is(Fault::NoBinding) {
                    self.saw(W_REPLAY);
                    return true;
                }
                let m = usize::from(late.m);
                let by = if late.own { By::Late } else { By::Machine };
                let verdict = self.judge(s, m, late.request, by, true, false);
                self.note(s, m, late.request, by, verdict);
                !matches!(verdict, Verdict::Waits | Verdict::Beyond)
            }
            Action::Learn(m, order) => {
                let Some(new) = self.generate(s, usize::from(m), false) else {
                    return false;
                };
                s.machines[usize::from(m)].next = Some((new, order));
                true
            }
            Action::Advance => {
                s.issuer.epoch += 1;
                true
            }
            Action::Rise(epoch) => {
                let all = [None; 2];
                let in_time = |m| {
                    cfg.late_secret && Self::waits_for_a_secret(s, m) || cfg.is(Fault::RiseEarly)
                };
                if !self.unreached(s, epoch, all).all(in_time) {
                    return false;
                }
                self.check_rise(s, epoch, all, false);
                self.sign(s, epoch, Creds::default(), false, false)
            }
            Action::Revoke(c) => {
                let done = self.revoke(s, c);
                if done.is_none() {
                    self.saw(W_WAITED);
                    if s.held.is_some() {
                        return false;
                    }
                    s.held = Some(Held::Revocation(c));
                }
                done != Some(false) && Self::spend(s, REVOKE)
            }
            Action::WaitEnds(quiet) => {
                let Some(silent) = self.silent_at_the_deadline(s, quiet) else {
                    return false;
                };
                s.over = Some(silent);
                let done = match s.held.expect("what waits") {
                    Held::Revocation(c) => self.revoke(s, c),
                    Held::Rotation(m) => self.judge_asked(s, usize::from(m)),
                };
                s.over = None;
                if done.is_some() {
                    s.held = None;
                } else {
                    s.broke |= P17;
                }
                done != Some(false) && (quiet.is_none() || Self::spend(s, QUIET))
            }
            Action::Disable(m) => {
                s.issuer.rec[usize::from(m)].enabled = false;
                s.excluded[usize::from(m)] = true;
                Self::spend(s, DISABLE)
            }
            Action::Provision(m) => self.provision(s, usize::from(m)),
            Action::NewNumber(m) => {
                let rec = &mut s.issuer.rec[usize::from(m)];
                s.given[usize::from(m)] = Some(Given::NewSecret {
                    certified: rec.certified.is_some(),
                });
                rec.number += 1;
                rec.fresh = cfg.is(Fault::FirstByNumber);
                if cfg.is(Fault::NewSecretClearsKey) {
                    rec.certified = None;
                }
                Self::spend(s, MASTER)
            }
            Action::SecretArrives(m) => self.take_in(s, usize::from(m)),
            Action::Order(m) => {
                let free = s.issuer.orders.iter().position(|o| o.names.is_none());
                let Some(o) = free else {
                    return false;
                };
                s.issuer.orders[o].names = Some(m);
                Self::spend(s, ORDER)
            }
            Action::Withdraw(o) => {
                s.issuer.orders[usize::from(o)].withdrawn = true;
                s.spent[usize::from(o)] = true;
                Self::spend(s, WITHDRAW)
            }
            Action::RetireSuite => {
                let epoch = s.issuer.floor.epoch;
                Self::spend(s, RETIRE) && self.sign(s, epoch, Creds::default(), true, false)
            }
            Action::Leave(m) => {
                let mach = &mut s.machines[usize::from(m)];
                mach.away = true;
                mach.conn = Conn::None;
                mach.beside = None;
                Self::spend(s, AWAY)
            }
            Action::Return(m) => {
                s.machines[usize::from(m)].away = false;
                true
            }
            Action::LoseKeyPair(m) => {
                let mach = &mut s.machines[usize::from(m)];
                mach.key = None;
                mach.next = None;
                mach.cred = None;
                mach.conn = Conn::None;
                mach.beside = None;
                mach.renewed = false;
                mach.lost = true;
                Self::spend(s, LOSE)
            }
            Action::IssuerCrash => {
                if let Some(disk) = s.disk.take() {
                    s.issuer = disk;
                }
                if cfg.is(Fault::MarkVolatile) {
                    s.issuer.rec.iter_mut().for_each(|r| r.contested = false);
                }
                for mach in &mut s.machines {
                    if matches!(mach.conn, Conn::Asked(_)) {
                        mach.conn = Conn::None;
                    }
                    mach.beside = mach.beside.filter(|b| b.answer.is_some());
                }
                s.late.clear();
                Self::spend(s, ICRASH)
            }
            Action::IssuerStores => s.disk.take().is_some(),
            Action::MachineCrash(m) => {
                let mach = &mut s.machines[usize::from(m)];
                mach.conn = Conn::None;
                mach.beside = None;
                mach.torn = false;
                if cfg.is(Fault::FirstKeyNotStored) && mach.cred.is_none() {
                    mach.key = None;
                }
                if cfg.is(Fault::OrderNotStored) {
                    // It holds a second key pair, and no order to ask with: it goes on over the
                    // first.
                    mach.next = None;
                    mach.renewed = false;
                }
                for ch in &mut s.channels {
                    if ch.is_some_and(|ch| ch.ends.contains(&m)) {
                        *ch = None;
                    }
                }
                Self::spend(s, MCRASH)
            }
            Action::InstallRest(m) => {
                let m = usize::from(m);
                let held = s.machines[m].floor.expect("a floor");
                let whole = s.signed.iter().rfind(|f| f.seq == held.seq);
                s.machines[m].floor = whole.copied();
                s.machines[m].torn = false;
                self.end_channels(s, m, false);
                true
            }
            Action::Meet(m, at) => {
                let floor = s.signed[usize::from(at)];
                self.install(s, usize::from(m), floor, false);
                true
            }
            Action::TakeSecret(m) => {
                s.secrets[usize::from(m)] = s.machines[usize::from(m)].number;
                Self::spend(s, SECRET)
            }
            Action::TakeKey(m) => {
                let Some(key) = s.machines[usize::from(m)].key else {
                    return false;
                };
                s.keys |= key.bit();
                Self::spend(s, KEY)
            }
            Action::PartyEnrolls(m, key) => {
                let number = s.secrets[usize::from(m)].max(1);
                self.party_asks(s, usize::from(m), Request::Enroll { number, key })
            }
            Action::PartyRotates(m, old, new, order) => {
                let number = s.secrets[usize::from(m)];
                let number = if number == 0 {
                    s.issuer.rec[usize::from(m)].number
                } else {
                    number
                };
                let request = Request::Rotate {
                    number,
                    old,
                    new,
                    order,
                };
                self.party_asks(s, usize::from(m), request)
            }
            Action::PartyRenews(under) => {
                let request = Request::Renew {
                    under,
                    over: under.key(),
                };
                let verdict = self.judge(s, under.machine(), request, By::Party, true, false);
                self.note(s, under.machine(), request, By::Party, verdict);
                matches!(verdict, Verdict::Granted(..))
            }
            Action::Opens(..)
            | Action::PartyOpens(..)
            | Action::Accepts(_)
            | Action::Completes(_)
            | Action::Sends(..)
            | Action::Acts(..)
            | Action::Closes(_) => self.channel_step(s, action),
        }
    }

    /// Provisioned again after an exclusion, once no credential of the machine stands: a higher
    /// number, a new secret, and the machine discards its key pairs (L1862, L1892). Its orders stay
    /// (L1927).
    fn provision(&self, s: &mut State, m: usize) -> bool {
        let beside = matches!(
            self.cfg.fault,
            Fault::ProvisionedBesideOne | Fault::SkipOneHolder { beside: true }
        );
        if !beside && !Self::standing(&s.issuer, m).is_empty() {
            return false;
        }
        for c in s.issuer.issued.of(m).iter() {
            s.dropped |= c.key().bit();
        }
        let rec = &mut s.issuer.rec[m];
        rec.number += 1;
        rec.enabled = true;
        rec.certified = None;
        rec.contested = false;
        s.enrolled[m] = None;
        s.excluded[m] = false;
        s.taken[m] = false;
        s.to_mark[m] = false;
        s.given[m] = Some(Given::Provisioning);
        if !self.cfg.posted {
            self.take_in(s, m);
        }
        Self::spend(s, PROVISION)
    }

    /// The second party asks on a connection of its own, and the issuer judges it.
    fn party_asks(&self, s: &mut State, m: usize, request: Request) -> bool {
        let (Request::Enroll { number, .. } | Request::Rotate { number, .. }) = request else {
            return false;
        };
        let code = s.secrets[m] == number;
        let current = s.secrets[m] == s.issuer.rec[m].number;
        let before = s.enrolled[m];
        let verdict = self.judge(s, m, request, By::Party, code, false);
        self.note(s, m, request, By::Party, verdict);
        if let Verdict::Granted(_, how) = verdict {
            s.taken[m] |= matches!(how, How::First | How::Rotated(..));
            let over = s.enrolled[m].expect("a certified key").0;
            let of = usize::from(over / OWN);
            if over < PARTY && of != m {
                s.taken[of] = true;
                self.saw(W_KEY_ELSEWHERE);
            }
            let holds = |k: Key| s.keys & k.bit() != 0;
            if !current && (0..PARTY).any(|k| holds(Key(k))) {
                s.broke |= P6K;
            } else if !current || before.is_some_and(|k| !holds(k)) {
                s.broke |= P6;
            }
        }
        matches!(verdict, Verdict::Granted(..) | Verdict::Refused)
    }

    fn channel_step(&self, s: &mut State, action: Action) -> bool {
        let free = s.channels.iter().position(Option::is_none);
        match action {
            Action::Opens(from, to) => {
                let (Some(at), mach) = (free, s.machines[usize::from(from)]) else {
                    return false;
                };
                if matches!(self.cfg.fault, Fault::InitiatorNamesPeer { .. })
                    && s.named[usize::from(from)][usize::from(to)].is_none()
                {
                    // Its opening goes first, and it cannot build the proof.
                    return false;
                }
                s.channels[at] = Some(Channel {
                    ends: [from, to],
                    creds: [mach.cred, None],
                    opening: mach.floor.map(|f| (1, f)),
                    open: [false; 2],
                    unread: [false; 2],
                });
                Self::spend(s, OPEN)
            }
            Action::PartyOpens(cred, to) => {
                let Some(at) = free else {
                    return false;
                };
                // The floor that it sends is an old one: the first.
                s.channels[at] = Some(Channel {
                    ends: [IMPOSTOR, to],
                    creds: [Some(cred), None],
                    opening: Some((1, s.signed[0])),
                    open: [false; 2],
                    unread: [false; 2],
                });
                Self::spend(s, OPEN)
            }
            Action::Accepts(at) | Action::Completes(at) => {
                let at = usize::from(at);
                let side = usize::from(matches!(action, Action::Accepts(_)));
                let Some(ch) = s.channels[at].as_mut() else {
                    return false;
                };
                let Some((to, floor)) = ch.opening.take() else {
                    return false;
                };
                debug_assert_eq!(usize::from(to), side);
                let m = usize::from(ch.ends[side]);
                if side == 1 {
                    ch.creds[1] = s.machines[m].cred;
                }
                let ends = ch.ends.map(usize::from);
                let names = matches!(self.cfg.fault, Fault::InitiatorNamesPeer { .. })
                    && ends[0] < MACHINES;
                let named = !names || side == 0 || s.named[ends[0]][m] == s.machines[m].cred;
                if !named || !self.judge_opening(s, at, side, floor) {
                    if side == 1 {
                        s.channels[at] = None;
                    }
                    return true;
                }
                let held = s.machines.get(m).and_then(|mach| mach.floor);
                let ch = s.channels[at].as_mut().expect("a channel");
                ch.open[side] = true;
                if names {
                    s.named[m][ends[1 - side]] = ch.creds[1 - side];
                }
                if side == 1 {
                    ch.opening = held.map(|f| (0, f));
                    if ch.creds[0].is_some_and(|c| s.issuer.floor.refuses(c)) {
                        self.saw(W_OLD_FLOOR);
                    }
                }
                true
            }
            Action::Sends(at, side) => {
                let ch = s.channels[usize::from(at)].as_mut().expect("a channel");
                ch.unread[usize::from(1 - side)] = true;
                Self::spend(s, SEND)
            }
            Action::Acts(at, side) => {
                let ch = s.channels[usize::from(at)].as_mut().expect("a channel");
                ch.unread[usize::from(side)] = false;
                let ch = *ch;
                if Self::end_refused(s, &ch, usize::from(side)) {
                    s.broke |= P8;
                }
                self.saw(W_ACTED);
                true
            }
            Action::Closes(at) => s.channels[usize::from(at)].take().is_some(),
            _ => false,
        }
    }
}

impl Model for Trust {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let cfg = &self.cfg;
        let first = Floor {
            seq: 1,
            epoch: 1,
            revoked: Creds::default(),
            retired: false,
        };
        let mut issuer = Issuer {
            epoch: 1,
            floor: first,
            early: false,
            rec: [Record {
                number: 0,
                enabled: false,
                certified: None,
                contested: false,
                fresh: false,
            }; MACHINES],
            orders: [Order::default(); 2],
            certified: 0,
            issued: Creds::default(),
        };
        let mut machines = [Machine {
            number: 0,
            key: None,
            next: None,
            made: 0,
            cred: None,
            floor: None,
            conn: Conn::None,
            beside: None,
            away: cfg.apart,
            torn: false,
            asked: false,
            top: 0,
            lost: false,
            renewed: false,
        }; MACHINES];
        let mut enrolled = [None; MACHINES];
        for m in 0..cfg.machines {
            issuer.rec[m].number = 1;
            issuer.rec[m].enabled = true;
            machines[m].number = 1;
            if cfg.enrolled {
                let key = Key(m as u8 * OWN);
                let c = Cred::new(1, m, key);
                self.certify(&mut issuer, m, key);
                issuer.issued = issuer.issued.and(Creds::one(c));
                enrolled[m] = Some(key);
                let mach = &mut machines[m];
                mach.key = Some(key);
                mach.made = 1;
                mach.cred = Some(c);
                mach.floor = Some(first);
                mach.top = 1;
            }
        }
        let named = match cfg.fault {
            Fault::InitiatorNamesPeer { known: true } => {
                vec![machines.map(|mach| mach.cred); MACHINES]
            }
            Fault::InitiatorNamesPeer { known: false } => vec![[None; MACHINES]; MACHINES],
            _ => Vec::new(),
        };
        let first = State {
            issuer,
            disk: None,
            signed: vec![first],
            held: None,
            over: None,
            given: [None; MACHINES],
            machines,
            late: Vec::new(),
            channels: [None; 2],
            named,
            secrets: [0; MACHINES],
            keys: Key(PARTY).bit() | Key(PARTY + 1).bit(),
            left: cfg.left,
            out: issuer.issued,
            enrolled,
            replaced: 0,
            dropped: 0,
            excluded: [false; MACHINES],
            taken: [false; MACHINES],
            to_mark: [false; MACHINES],
            made_on: [None; 2],
            spent: [false; 2],
            broke: 0,
        };
        let begun = cfg.after.iter().fold(first, |s, a| {
            self.next_state(&s, *a).expect("a step to begin with")
        });
        vec![begun]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let cfg = &self.cfg;
        let i = &s.issuer;
        for m in 0..cfg.machines {
            let (n, mach, rec) = (m as u8, &s.machines[m], &i.rec[m]);
            match mach.conn {
                Conn::None if !mach.away => {
                    let accepted = Self::accepted(mach);
                    let stale = mach
                        .cred
                        .is_some_and(|c| i.epoch > c.epoch() || i.floor.refuses(c));
                    if cfg.may && accepted && mach.next.is_none() {
                        out.push(Action::AskAnyway(n));
                    }
                    if mach.next.is_some() || !accepted || stale {
                        out.push(Action::Ask(n));
                    }
                    if s.left[OTHER] > 0 && accepted && mach.next.is_none() {
                        out.push(Action::AskOther(n));
                    }
                    if accepted
                        && mach.next.is_none()
                        && mach.cred.is_some_and(|c| !i.floor.refuses(c))
                    {
                        for (o, order) in i.orders.iter().enumerate() {
                            if order.names == Some(n) && self.unused(order) {
                                out.push(Action::Learn(n, o as u8));
                            }
                        }
                    }
                }
                Conn::None => {}
                // Where an exchange is one step, only a rotation that waits is seen here. Its
                // connection may end before it is answered, and the same request comes again.
                Conn::Asked(_) if cfg.swift => out.push(Action::Judge(n)),
                Conn::Asked(_) => {
                    out.push(Action::Judge(n));
                    out.push(Action::GiveUp(n));
                    if s.left[LATE] > 0 {
                        out.push(Action::HeldBack(n));
                    }
                    if s.left[REPLAY] > 0 {
                        out.push(Action::Record(n));
                    }
                }
                Conn::Answered(_) => {
                    out.push(Action::Receive(n));
                    out.push(Action::GiveUp(n));
                }
            }
            match mach.beside {
                None if mach.next.is_some()
                    && !mach.away
                    && cfg.beside != Meanwhile::Never
                    && Self::accepted(mach)
                    && mach
                        .cred
                        .is_some_and(|c| c.epoch() < i.epoch && !i.floor.refuses(c)) =>
                {
                    out.push(Action::AskBeside(n));
                }
                None => {}
                Some(b) => {
                    out.push(if b.answer.is_some() {
                        Action::ReceiveBeside(n)
                    } else {
                        Action::JudgeBeside(n)
                    });
                    out.push(Action::LoseBeside(n));
                }
            }
            if cfg.meet {
                for (at, f) in s.signed.iter().enumerate() {
                    if mach.floor != Some(*f) {
                        out.push(Action::Meet(n, at as u8));
                    }
                }
            }
            if mach.away {
                if !cfg.apart {
                    out.push(Action::Return(n));
                }
            } else if s.left[AWAY] > 0 {
                out.push(Action::Leave(n));
            }
            if s.left[LOSE] > 0 && mach.key.is_some() {
                out.push(Action::LoseKeyPair(n));
            }
            if s.left[MCRASH] > 0 {
                out.push(Action::MachineCrash(n));
            }
            if mach.torn {
                out.push(Action::InstallRest(n));
            }
            if s.left[DISABLE] > 0 && rec.enabled {
                out.push(Action::Disable(n));
            }
            if s.left[PROVISION] > 0 && s.excluded[m] {
                out.push(Action::Provision(n));
            }
            if s.left[MASTER] > 0 && rec.enabled {
                out.push(Action::NewNumber(n));
            }
            if s.given[m].is_some() {
                out.push(Action::SecretArrives(n));
            }
            if s.left[ORDER] > 0 && !(cfg.orders_first && s.dropped != 0) {
                out.push(Action::Order(n));
            }
            if s.left[SECRET] > 0
                && s.secrets[m] != mach.number
                && (cfg.window || s.enrolled[m].is_some())
            {
                out.push(Action::TakeSecret(n));
            }
            if s.left[KEY] > 0 && mach.key.is_some_and(|k| s.keys & k.bit() == 0) {
                out.push(Action::TakeKey(n));
            }
        }
        // A rotation period after the last advance the floor has risen to the newest epoch, before
        // the next one (L1846).
        let risen = i.epoch == i.floor.epoch || cfg.is(Fault::AdvanceBeforeTheRise);
        if i.epoch < cfg.epochs && risen {
            out.push(Action::Advance);
        }
        for epoch in i.floor.epoch + 1..=i.epoch {
            out.push(Action::Rise(epoch));
        }
        if s.left[REVOKE] > 0 {
            for m in 0..cfg.machines {
                out.extend(Self::standing(i, m).iter().map(Action::Revoke));
            }
        }
        if s.held.is_some() {
            out.push(Action::WaitEnds(None));
            if s.left[QUIET] > 0 {
                out.extend((0..cfg.machines as u8).map(|m| Action::WaitEnds(Some(m))));
            }
        }
        if s.left[RETIRE] > 0 {
            out.push(Action::RetireSuite);
        }
        if s.left[WITHDRAW] > 0 {
            for (o, order) in i.orders.iter().enumerate() {
                if order.names.is_some() && !s.spent[o] {
                    out.push(Action::Withdraw(o as u8));
                }
            }
        }
        for (at, late) in s.late.iter().enumerate() {
            if !s.late[..at].contains(late) {
                out.push(Action::JudgeLate(at as u8));
            }
        }
        if s.left[ICRASH] > 0 {
            out.push(Action::IssuerCrash);
        }
        if s.disk.is_some() {
            out.push(Action::IssuerStores);
        }
        self.party_actions(s, out);
        self.channel_actions(s, out);
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        self.step(&mut s, action).then_some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        macro_rules! always {
            ($($bit:ident)*) => {
                vec![$(Property::always(name_of($bit), |m: &Trust, s: &State| {
                    !m.breaks(s, $bit)
                })),*]
            };
        }
        always!(P1 P2 P2B P2C P3 P3C P3S P4 P5 P6 P6K P7 P7R P8 P9A P9B P10 P11 P12 P13 P14 P15 P16 P17)
    }
}

impl Trust {
    /// What the second party can ask that is not refused for its code.
    fn party_actions(&self, s: &State, out: &mut Vec<Action>) {
        let cfg = &self.cfg;
        let i = &s.issuer;
        let holds = |k: Key| s.keys & k.bit() != 0;
        // Its second key only once a credential was given out over its first.
        let second = !s.out.over(Key(PARTY)).is_empty();
        let usable = |k: Key| holds(k) && (k.0 <= PARTY || second);
        for m in 0..cfg.machines {
            let n = m as u8;
            let any = cfg.is(Fault::AnyNumber) || cfg.left[MASTER] > 0;
            let code = s.secrets[m] != 0 && (any || s.secrets[m] == i.rec[m].number);
            if !code && !cfg.is(Fault::NoCode) {
                continue;
            }
            for k in (0..KEYS).map(Key).filter(|k| usable(*k)) {
                out.push(Action::PartyEnrolls(n, k));
                for (o, order) in i.orders.iter().enumerate() {
                    if order.names != Some(n) && !cfg.is(Fault::AnyOrder) {
                        continue;
                    }
                    for new in (0..KEYS).map(Key).filter(|new| *new != k && holds(*new)) {
                        out.push(Action::PartyRotates(n, k, new, o as u8));
                    }
                }
            }
        }
        for c in s.out.iter().filter(|c| holds(c.key())) {
            if c.epoch() < i.epoch && (!i.floor.refuses(c) || cfg.is(Fault::RenewalUnderARefused)) {
                out.push(Action::PartyRenews(c));
            }
        }
    }

    fn channel_actions(&self, s: &State, out: &mut Vec<Action>) {
        let cfg = &self.cfg;
        if s.left[OPEN] > 0 && s.channels.contains(&None) {
            for from in 0..cfg.machines {
                for to in (0..cfg.machines).filter(|to| *to != from) {
                    let (f, t) = (&s.machines[from], &s.machines[to]);
                    if Self::accepted(f) && t.cred.is_some() {
                        out.push(Action::Opens(from as u8, to as u8));
                    }
                }
            }
            for c in s.out.iter().filter(|c| s.keys & c.key().bit() != 0) {
                for to in (0..cfg.machines).filter(|to| *to != c.machine()) {
                    out.push(Action::PartyOpens(c, to as u8));
                }
            }
        }
        for (at, ch) in s.channels.iter().enumerate() {
            let (Some(ch), at) = (ch, at as u8) else {
                continue;
            };
            match ch.opening {
                Some((1, _)) => out.push(Action::Accepts(at)),
                Some(_) => out.push(Action::Completes(at)),
                None => {}
            }
            for side in 0..2 {
                if ch.open[side] && ch.open[1 - side] && !ch.unread[1 - side] && s.left[SEND] > 0 {
                    out.push(Action::Sends(at, side as u8));
                }
                if ch.unread[side] && (ch.open[side] || cfg.is(Fault::UnreadKept)) {
                    out.push(Action::Acts(at, side as u8));
                }
            }
            out.push(Action::Closes(at));
        }
    }

    /// A step in words: what was asked, and how it was judged.
    fn tell(&self, s: &State, action: Action) -> String {
        let after = self.next_state(s, action).expect("a step of the path");
        let judged = |m: usize, request: Request, by: By, code: bool| {
            let verdict = self.judge(&mut s.clone(), m, request, by, code, false);
            format!("{action:?}: {request:?} -> {verdict:?}")
        };
        match action {
            Action::Ask(m) | Action::AskAnyway(m) | Action::AskOther(m) => {
                let mach = after.machines[usize::from(m)];
                format!("{action:?}: {:?}, holds {:?}", mach.conn, mach.cred)
            }
            Action::Learn(m, _) => {
                format!("{action:?}: next {:?}", after.machines[usize::from(m)].next)
            }
            Action::Judge(m) => match s.machines[usize::from(m)].conn {
                Conn::Asked(request) => judged(usize::from(m), request, By::Machine, true),
                _ => format!("{action:?}"),
            },
            Action::JudgeLate(at) => {
                let late = s.late[usize::from(at)];
                let by = if late.own { By::Late } else { By::Machine };
                judged(usize::from(late.m), late.request, by, true)
            }
            Action::Receive(m) | Action::AskBeside(m) | Action::ReceiveBeside(m) => {
                let mach = after.machines[usize::from(m)];
                format!("{action:?}: holds {:?}, {:?}", mach.cred, mach.floor)
            }
            Action::Rise(_) | Action::Revoke(_) | Action::WaitEnds(_) => {
                let i = &after.issuer;
                format!("{action:?}: {:?}, newest epoch {}", i.floor, i.epoch)
            }
            _ => format!("{action:?}"),
        }
    }
}

// ----- the runs ----------------------------------------------------------------------------------

struct Found {
    states: usize,
    broken: u32,
    seen: u64,
}

/// The whole reachable graph, by `stateright`.
fn explore(cfg: &Config) -> Found {
    let model = Trust::new(cfg.clone());
    let seen = Arc::clone(&model.seen);
    let checker = model
        .checker()
        .target_state_count(cfg.steps)
        .spawn_bfs()
        .join();
    assert!(
        checker.state_count() < cfg.steps,
        "a run of more than {} steps ({} states): too large a configuration",
        cfg.steps,
        checker.unique_state_count()
    );
    let discoveries = checker.discoveries();
    let broken = PROPERTIES
        .iter()
        .filter(|(_, n)| discoveries.contains_key(n))
        .fold(0, |set, (b, _)| set | b);
    Found {
        states: checker.unique_state_count(),
        broken,
        seen: seen.load(Ordering::Relaxed),
    }
}

/// The shortest run that breaks each of the properties, by a breadth-first search of its own:
/// `stateright` keeps the last state of a block that breaks one, and not the first.
fn shortest(cfg: &Config, bits: u32) -> Vec<(u32, Vec<String>)> {
    let model = Trust::new(cfg.clone());
    let mut ids: HashMap<State, usize> = HashMap::new();
    let mut from: Vec<Option<(usize, Action)>> = Vec::new();
    let mut queue = VecDeque::new();
    let first = model.init_states().remove(0);
    ids.insert(first.clone(), 0);
    from.push(None);
    queue.push_back((0, first));
    let mut found = Vec::new();
    let mut actions = Vec::new();
    while let Some((id, s)) = queue.pop_front() {
        for (bit, _) in PROPERTIES {
            let wanted = bits & bit != 0 && !found.iter().any(|(b, _)| *b == bit);
            if wanted && model.breaks(&s, bit) {
                let mut path = Vec::new();
                let mut at = id;
                while let Some((before, a)) = from[at] {
                    path.push(a);
                    at = before;
                }
                path.reverse();
                let mut t = model.init_states().remove(0);
                let told = path
                    .into_iter()
                    .map(|a| {
                        let line = model.tell(&t, a);
                        t = model.next_state(&t, a).expect("a step of the path");
                        line
                    })
                    .collect();
                found.push((bit, told));
            }
        }
        if found.len() == bits.count_ones() as usize {
            break;
        }
        actions.clear();
        model.actions(&s, &mut actions);
        for a in actions.drain(..) {
            let Some(t) = model.next_state(&s, a) else {
                continue;
            };
            let next = ids.len();
            if let Entry::Vacant(entry) = ids.entry(t) {
                queue.push_back((next, entry.key().clone()));
                entry.insert(next);
                from.push(Some((id, a)));
            }
        }
    }
    found
}

fn tell_all(name: &str, cfg: &Config, bits: u32) {
    for (bit, path) in shortest(cfg, bits) {
        eprintln!("{name}: {} broken in {} steps:", name_of(bit), path.len());
        for (n, step) in path.iter().enumerate() {
            eprintln!("  {}. {step}", n + 1);
        }
    }
}

/// Every state of the run: exactly the properties of `but` are broken, and each witness named is
/// reached.
#[track_caller]
fn holds_but(name: &str, cfg: &Config, but: u32, witnesses: u64) {
    let started = Instant::now();
    let found = explore(cfg);
    if found.broken != but {
        tell_all(name, cfg, found.broken & !but);
    }
    assert_eq!(
        names_of(found.broken),
        names_of(but),
        "{name}: {} states",
        found.states
    );
    for (w, what) in WITNESSES {
        assert!(
            witnesses & w == 0 || found.seen & w != 0,
            "{name}: {what} not reached ({} states)",
            found.states
        );
    }
    if but != 0 {
        tell_all(name, cfg, but);
    }
    eprintln!(
        "{name}: {} states, broken: {:?} ({:.1?})",
        found.states,
        names_of(found.broken),
        started.elapsed()
    );
}

#[track_caller]
fn holds(name: &str, cfg: &Config, witnesses: u64) {
    holds_but(name, cfg, 0, witnesses);
}

/// A fault's run must break each property named, by `stateright`'s search and by the shortest.
#[track_caller]
fn fails(name: &str, cfg: &Config, bits: u32) {
    let started = Instant::now();
    let checker = Trust::new(cfg.clone())
        .checker()
        .finish_when(HasDiscoveries::AllOf(names_of(bits).into_iter().collect()))
        .spawn_bfs()
        .join();
    for property in names_of(bits) {
        assert!(
            checker.discovery(property).is_some(),
            "{name} must break {property}; found {:?} in {} states",
            checker.discoveries().keys(),
            checker.unique_state_count()
        );
    }
    tell_all(name, cfg, bits);
    eprintln!(
        "{name}: {} states ({:.1?})",
        checker.unique_state_count(),
        started.elapsed()
    );
}

// ----- the rules as they are written -------------------------------------------------------------

/// One machine and its issuer: the first enrollment, renewals, lapses, and an enrollment beside a
/// credential that stands. Each request and each answer may be lost, each request replayed, and
/// the issuer and the machine may crash between any two steps (§7.10 L3081–L3085, L3098, L3114).
#[test]
fn enrollment_and_renewal() {
    let mut cfg = Config::new(1, false)
        .with(AWAY, 2)
        .with(ICRASH, 1)
        .with(MCRASH, 1)
        .with(OTHER, 1)
        .with(REPLAY, 1)
        .meeting();
    cfg.may = true;
    holds(
        "enrollment and renewal",
        &cfg,
        W_FIRST
            | W_REPEATED
            | W_LAPSED
            | W_RENEWED
            | W_OTHER_REFUSED
            | W_REPLAY
            | W_REFUSED_ENROLLS,
    );
}

/// Two orders for one machine, one of which may be withdrawn, with every request and answer lost
/// at any time, the floor risen past the old credential before the machine asks again, and any
/// statement met from a peer first (§7.10 L3122–L3126, L3130, L3132–L3137).
#[test]
fn key_rotation() {
    let cfg = Config::new(1, true)
        .with(AWAY, 1)
        .with(ORDER, 2)
        .with(WITHDRAW, 1)
        .with(ICRASH, 1)
        .with(MCRASH, 1)
        .meanwhile()
        .meeting();
    holds(
        "key rotation",
        &cfg,
        W_ROTATED_ONE
            | W_ROTATED_TWO
            | W_ALREADY
            | W_ALREADY_LATER
            | W_NOT_ROTATED
            | W_LAPSED
            | W_MEANWHILE,
    );
}

/// Two machines, each asked to rotate, their requests interleaved with a renewal and a rise.
#[test]
fn key_rotation_of_two_machines() {
    let cfg = Config::new(2, true)
        .epochs(2)
        .seqs(4)
        .with(ORDER, 2)
        .meanwhile();
    holds(
        "key rotation of two machines",
        &cfg,
        W_ROTATED_ONE | W_ROTATED_TWO | W_ALREADY | W_RENEWED,
    );
}

/// L1896, §7.10 L3096, L3102–L3104, L3129: a copy of the secret, taken after the first enrollment,
/// is refused beside a credential that stands and at a lapse, over any key and before and after a
/// rotation; an old secret is refused once the machine is provisioned again.
#[test]
fn a_secret_taken_after_the_first_enrollment() {
    let cfg = Config::new(1, false)
        .with(AWAY, 1)
        .with(SECRET, 1)
        .with(ORDER, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1)
        .with(ICRASH, 1);
    holds(
        "a secret taken after the first enrollment",
        &cfg,
        W_SECRET_BESIDE | W_SECRET_LAPSE | W_ROTATED_ONE | W_AGAIN | W_LAPSED,
    );
}

/// L1897, §7.10 L3105–L3110: taken before the first enrollment, it may yield the identity, which
/// the text states as its residual risk. The machine is then refused, with the mark, and comes
/// back once it is excluded with every credential revoked, and provisioned again.
#[test]
fn a_secret_taken_before_the_first_enrollment() {
    let cfg = Config::new(1, false)
        .window()
        .with(AWAY, 1)
        .with(SECRET, 2)
        .with(REVOKE, 2)
        .with(PROVISION, 1);
    holds(
        "a secret taken before the first enrollment",
        &cfg,
        W_WINDOW | W_AGAIN | W_FIRST | W_SECRET_BESIDE,
    );
}

/// L1955, §7.10 L3139–L3143: a copy of the private key alone renews while its credential stands,
/// and takes no enrollment and no rotation; after the rotation it renews nothing.
#[test]
fn a_key_taken_without_the_secret() {
    let cfg = Config::new(1, true)
        .with(AWAY, 1)
        .with(KEY, 2)
        .with(ORDER, 2)
        .with(WITHDRAW, 1)
        .meanwhile()
        .meeting();
    holds(
        "a key taken without the secret",
        &cfg,
        W_ROTATED_TWO | W_RENEWED,
    );
}

/// L1906, L1956, §7.10 L3144–L3149: a holder of both may rotate first, outside the fault model;
/// whichever asks second is refused, and marks the record.
#[test]
fn a_key_and_its_secret_together() {
    let cfg = Config::new(1, true)
        .with(AWAY, 1)
        .with(KEY, 1)
        .with(SECRET, 1)
        .with(ORDER, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1);
    holds(
        "a key and its secret together",
        &cfg,
        W_PARTY_ROTATED | W_MACHINE_SECOND | W_REPLACED_REFUSED | W_AGAIN,
    );
}

/// L1890, L1957, §7.10 L3111–L3113.
#[test]
fn a_lost_key_pair() {
    let cfg = Config::new(1, true)
        .with(AWAY, 1)
        .with(LOSE, 1)
        .with(ORDER, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1)
        .meanwhile();
    holds("a lost key pair", &cfg, W_LOST_PAIR | W_AGAIN);
}

/// L1854, L1892, §7.10 L3094, L3100: a departure in good order and an exclusion by revocation, and
/// the machine provisioned again once none of its credentials stands.
#[test]
fn exclusion_and_departure() {
    let cfg = Config::new(1, true)
        .with(AWAY, 1)
        .with(DISABLE, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1)
        .with(ORDER, 1)
        .with(ICRASH, 1)
        .meeting();
    holds(
        "exclusion and departure",
        &cfg,
        W_DISABLED_REFUSED | W_AGAIN | W_ROTATED_ONE,
    );
}

/// L1846, §7.10 L3168–L3171: three machines meet the statements of two revocations and two rises
/// in every order, each of them again and again, and restart between any two.
#[test]
fn floors_in_any_order() {
    let cfg = Config::new(3, true)
        .apart()
        .with(REVOKE, 2)
        .with(MCRASH, 1)
        .meeting();
    holds("floors in any order", &cfg, 0);
}

/// L1848–L1852, L1949, §7.10 L3086–L3095: revocations and a key rotation that pass a bound of 1
/// and of 2, with one machine out of the issuer's reach.
#[test]
fn the_bound_and_the_forced_rise() {
    for (bound, machines) in [(1, 2), (2, 3)] {
        let cfg = Config::new(machines, true)
            .swift()
            .steps(12_000_000)
            .bound(bound)
            .with(AWAY, 1)
            .with(REVOKE, 2)
            .with(ORDER, 1);
        holds(
            &format!("a bound of {bound}"),
            &cfg,
            W_FORCED | W_FORCED_ROTATION | W_EARLY | W_WAITED | W_LAPSED,
        );
    }
}

/// L1959, L1971, L1976, §7.10 L3118, L3124, L3180: a channel between two machines through a
/// revocation, a rotation, a renewal and a rise, with a record in flight each way.
#[test]
fn channels_between_two_machines() {
    let cfg = Config::new(2, true)
        .swift()
        .epochs(2)
        .seqs(3)
        .with(REVOKE, 1)
        .with(ORDER, 1)
        .with(OPEN, 1)
        .with(SEND, 2)
        .meanwhile()
        .meeting();
    holds(
        "channels between two machines",
        &cfg,
        W_ACTED | W_OWN_CLOSED | W_PEER_CLOSED | W_UNREAD,
    );
}

/// L1945, L1959, §7.10 L3139–L3141: a holder of a copied key opens a channel to a peer whose floor
/// is old; the peer closes it when the machine's own opening brings the newer floor.
#[test]
fn a_channel_of_a_holder_of_the_key() {
    let cfg = Config::new(2, true)
        .swift()
        .steps(12_000_000)
        .epochs(2)
        .seqs(3)
        .with(KEY, 1)
        .with(ORDER, 1)
        .with(OPEN, 2)
        .with(SEND, 2);
    holds(
        "a channel of a holder of the key",
        &cfg,
        W_ACTED | W_PEER_CLOSED | W_OLD_FLOOR,
    );
}

/// Two machines and a second party that copies a secret and a private key of either.
#[test]
fn two_machines_with_a_second_party() {
    let cfg = Config::new(2, true)
        .swift()
        .epochs(2)
        .with(REVOKE, 2)
        .with(PROVISION, 1)
        .with(ORDER, 1)
        .with(SECRET, 1)
        .with(KEY, 1);
    holds(
        "two machines with a second party",
        &cfg,
        W_AGAIN | W_PARTY_ROTATED | W_MACHINE_SECOND | W_SECRET_BESIDE,
    );
}

/// Every event of an operator, of the network and of the machine together, one of each, without a
/// second party. About 25 s, and so not run by default.
#[test]
#[ignore]
fn every_event_of_one_machine() {
    let cfg = Config::new(1, false)
        .steps(60_000_000)
        .with(AWAY, 1)
        .with(REVOKE, 2)
        .with(DISABLE, 1)
        .with(PROVISION, 1)
        .with(ORDER, 1)
        .with(WITHDRAW, 1)
        .with(ICRASH, 1)
        .with(LOSE, 1)
        .with(OTHER, 1)
        .meanwhile();
    holds("every event of one machine", &cfg, W_AGAIN | W_LOST_PAIR);
}

/// The same with a second party, which copies a secret and a private key. About 25 s, and so not
/// run by default.
#[test]
#[ignore]
fn every_event_with_a_second_party() {
    let cfg = Config::new(1, true)
        .steps(60_000_000)
        .with(AWAY, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1)
        .with(ORDER, 1)
        .with(ICRASH, 1)
        .with(SECRET, 1)
        .with(KEY, 1)
        .with(LOSE, 1);
    holds(
        "every event with a second party",
        &cfg,
        W_AGAIN | W_LOST_PAIR | W_PARTY_ROTATED | W_MACHINE_SECOND,
    );
}

// ----- the rules that the tenth draft added ------------------------------------------------------

/// L1910, the third cause of the mark: the network holds a request of an honest machine back past
/// the end of its connection at the machine, and it reaches the issuer once a rotation has
/// replaced its key. (9b) holds with that cause set apart: no other request of an honest machine
/// marks a record.
#[test]
fn a_late_request_sets_the_mark() {
    let cfg = Config::new(1, false).epochs(2).with(ORDER, 1).with(LATE, 1);
    holds("a request held back", &cfg, W_LATE_MARK);
    let cfg = Config::new(1, false)
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(LATE, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1)
        .with(ICRASH, 1);
    holds(
        "a request held back, with an exclusion",
        &cfg,
        W_LATE_MARK | W_AGAIN,
    );
}

/// L1880, L1920, L1932, §7.10 L3114: no key is certified twice, for the same machine or another,
/// by a first enrollment or by a rotation, whoever holds it. The price: a party that has the
/// private key of a machine that has not enrolled yet, and the secret of another, has that key
/// certified there, and the machine is refused. That takes a disclosed private key (§6.5.1).
#[test]
fn a_key_is_certified_once() {
    let another = Config::new(2, false)
        .window()
        .epochs(1)
        .with(KEY, 1)
        .with(SECRET, 1)
        .with(ORDER, 1);
    holds(
        "a replaced key at another machine",
        &another,
        W_CERTIFIED_REFUSED | W_KEY_ELSEWHERE,
    );
    let earlier = Config::new(1, true)
        .window()
        .with(KEY, 1)
        .with(SECRET, 1)
        .with(ORDER, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1);
    holds(
        "a key of an earlier provisioning",
        &earlier,
        W_CERTIFIED_REFUSED | W_AGAIN,
    );
    let rotated = Config::new(1, true)
        .swift()
        .epochs(2)
        .with(KEY, 2)
        .with(SECRET, 1)
        .with(ORDER, 2)
        .with(REVOKE, 1)
        .with(PROVISION, 1);
    holds("a rotation to a key certified before", &rotated, W_AGAIN);
}

/// L1593, L1846, L1850: three credentials of a machine stand where an early advance is made with
/// the newest epoch ahead of the floor already, and never a fourth.
#[test]
fn three_credentials_stand_at_most() {
    let cfg = Config::new(2, true)
        .swift()
        .bound(2)
        .epochs(5)
        .with(REVOKE, 2)
        .with(ORDER, 1);
    holds("credentials that stand", &cfg, W_EARLY | W_THREE);
    // A key rotation then lists the three of them (L1949).
    let cfg = Config::new(2, true)
        .swift()
        .bound(6)
        .with(REVOKE, 1)
        .with(ORDER, 2);
    holds(
        "three credentials listed",
        &cfg,
        W_EARLY | W_THREE | W_ROTATED_THREE,
    );
}

/// L1846, L2033, §7.10 L3172: a statement carries on each revocation at or above its epoch and
/// each retired suite. One that raises the epoch lists the revocations below it no more, and is
/// installed. Two machines hold the same floors, whatever they met and in whatever order.
#[test]
fn what_a_floor_statement_carries_on() {
    holds(
        "what a floor carries on",
        &carrying(),
        W_LEFT_OUT | W_RETIRED,
    );
}

fn carrying() -> Config {
    Config::new(2, true)
        .swift()
        .epochs(2)
        .seqs(4)
        .with(RETIRE, 1)
        .with(REVOKE, 2)
        .with(AWAY, 1)
        .meeting()
}

/// L1866, §7.10 L3116: the master secret is lost, and not disclosed. An enabled record gets a
/// higher number and nothing else of it changes; the machine is given the new secret some time
/// after. Where the record holds a certified key, it keeps its key pair and a rotation under way:
/// no first enrollment follows. Where it holds none, it makes a new pair for that enrollment. Every
/// other machine goes on renewing, and one with a rotation under way should.
fn new_secret(machines: usize, enrolled: bool) -> Config {
    Config::new(machines, enrolled).with(MASTER, 1)
}

/// Renewals go on, a lapse ends over the certified key, and a rotation under way is judged as
/// before; with every request and answer lost at any time, and crashes of both.
#[test]
fn a_new_secret_in_a_rotation() {
    let cfg = new_secret(1, true)
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(ICRASH, 1)
        .with(MCRASH, 1)
        .meanwhile()
        .meeting();
    holds(
        "a new secret in a rotation",
        &cfg,
        W_NEW_RENEWAL
            | W_NEW_LAPSE
            | W_NEW_ALREADY
            | W_NEW_ROTATED
            | W_BETWEEN
            | W_OLD_NUMBER
            | W_MEANWHILE_SECRET,
    );
    let mut cfg = new_secret(1, true)
        .with(MASTER, 2)
        .with(AWAY, 1)
        .with(ORDER, 2)
        .with(WITHDRAW, 1)
        .meanwhile();
    cfg.may = true;
    holds(
        "two new secrets, two orders",
        &cfg,
        W_NEW_ALREADY | W_NEW_ROTATED | W_BETWEEN,
    );
}

/// The loss before the machine's first enrollment, or between its request and the answer, with a
/// second party that takes the old secret or the new one in that window.
#[test]
fn a_new_secret_before_the_first_enrollment() {
    let cfg = new_secret(1, false)
        .window()
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(SECRET, 2)
        .with(ICRASH, 1);
    holds(
        "a new secret before the first enrollment",
        &cfg,
        W_NEW_FIRST | W_OLD_NUMBER | W_OLD_SECRET | W_WINDOW | W_NEW_WINDOW,
    );
}

/// With an exclusion before, after or beside it: a disabled record gets no new secret, and its
/// next number by provisioning alone. With a machine that has lost its key pair, too.
#[test]
fn a_new_secret_and_an_exclusion() {
    for (what, event, witness) in [
        ("a disabled record", DISABLE, W_DISABLED_REFUSED),
        ("a lost key pair", LOSE, W_LOST_PAIR),
    ] {
        let cfg = new_secret(1, true)
            .steps(6_000_000)
            .with(AWAY, 1)
            .with(ORDER, 1)
            .with(event, 1)
            .with(REVOKE, 2)
            .with(PROVISION, 1);
        holds(
            &format!("a new secret and an exclusion, {what}"),
            &cfg,
            W_AGAIN | W_BETWEEN | witness,
        );
    }
}

/// A request held back past the end of its connection: under the old number it is refused without
/// the mark, and under the new one it marks by the third cause of L1910 alone.
#[test]
fn a_new_secret_and_a_late_request() {
    let cfg = new_secret(1, false)
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(LATE, 1)
        .with(ICRASH, 1);
    holds(
        "a new secret and a late request",
        &cfg,
        W_OLD_NUMBER | W_NEW_FIRST | W_LATE_MARK,
    );
}

/// A second party that holds the old secret, the new one, and the private key with either: a copy
/// of the new secret yields nothing that one of the old would not, beside a credential that stands
/// and at a lapse, and the old one yields nothing more, with the key too.
#[test]
fn a_new_secret_and_a_second_party() {
    let cfg = new_secret(1, true)
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(SECRET, 2)
        .with(KEY, 1)
        .meanwhile();
    holds(
        "a new secret and a second party",
        &cfg,
        W_OLD_SECRET | W_SECRET_BESIDE | W_SECRET_LAPSE | W_PARTY_ROTATED | W_MACHINE_SECOND,
    );
}

/// A second party, a rotation, an exclusion and a new secret together. About 10 s, and so not run
/// by default.
#[test]
#[ignore]
fn a_new_secret_with_every_event_of_a_second_party() {
    let cfg = new_secret(1, true)
        .steps(40_000_000)
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(SECRET, 1)
        .with(KEY, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1);
    holds(
        "a new secret, a second party and an exclusion",
        &cfg,
        W_OLD_SECRET | W_AGAIN | W_PARTY_ROTATED | W_MACHINE_SECOND | W_BETWEEN,
    );
}

/// Two machines that both get a new secret, with a revocation, an order and a bound of 1: the
/// forced rise finds one of them without its new secret.
#[test]
fn a_new_secret_and_a_forced_rise() {
    let cfg = new_secret(2, true)
        .swift()
        .bound(1)
        .with(MASTER, 2)
        .with(AWAY, 1)
        .with(REVOKE, 1)
        .with(ORDER, 1);
    holds(
        "a new secret and a forced rise",
        &cfg,
        W_FORCED_ROTATION | W_NEW_RENEWAL | W_NEW_LAPSE | W_NEW_ROTATED,
    );
}

/// L1866, "Past that": a machine that asks for a rotation is not answered before it has its new
/// secret. Where it renews meanwhile it stays in service. Where it does not, and a rotation period
/// ends in between, the rise refuses it, and (13) sets it apart; it then rotates and comes back by
/// itself, by (7).
#[test]
fn a_new_secret_later_than_a_period() {
    let mut cfg = new_secret(1, true)
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(ICRASH, 1)
        .meanwhile();
    cfg.late_secret = true;
    holds(
        "a new secret later than a period",
        &cfg,
        W_LATE_SECRET | W_MEANWHILE_SECRET | W_ROTATED_NONE | W_NEW_ROTATED | W_BETWEEN,
    );
}

// ----- the rules that the eleventh draft added ---------------------------------------------------

/// L1848, L1866, §7.10 L3088, L3089: a forced rise waits for a machine in reach that does not ask,
/// and the revocation with it, for an opening deadline and no longer. One such machine has no new
/// secret for its rotation yet, and does not renew meanwhile; it comes back by its rotation, once
/// it has the secret (7). Another is silent; it enrolls again by itself. One without its new secret
/// that does renew stays in service.
#[test]
fn a_forced_rise_waits_a_deadline_at_most() {
    let no_secret = waiting().with(MASTER, 1).with(ORDER, 1);
    holds(
        "a forced rise and a machine without its new secret",
        &no_secret,
        W_FORCED | W_WAITED | W_PASSED_SECRET | W_ROTATED_NONE | W_NEW_ROTATED | W_MEANWHILE_SECRET,
    );
    let late = waiting().with(QUIET, 1).with(ORDER, 1);
    holds(
        "a forced rise and a machine that does not ask",
        &late,
        W_FORCED | W_WAITED | W_PASSED_QUIET | W_LAPSED | W_REFUSED_ENROLLS | W_FORCED_ROTATION,
    );
    let begun = [Action::NewNumber(0), Action::Order(0), Action::Learn(0, 0)];
    let mut renewing = no_secret.epochs(3).after(&begun);
    renewing.steady = true;
    holds(
        "a forced rise and a machine that renews without its new secret",
        &renewing,
        W_FORCED | W_WAITED | W_MEANWHILE_SECRET | W_MEANWHILE_REVOKED | W_NEW_ROTATED,
    );
}

/// Two revocations that pass a bound of 1, with a third machine in reach.
fn waiting() -> Config {
    Config::new(3, true)
        .swift()
        .epochs(2)
        .bound(1)
        .with(REVOKE, 2)
        .meanwhile()
}

/// L1929: a machine renews over its old key while its rotation has no answer, or does not, with the
/// request and the answer of each lost, held back and overtaken by the other's. A rotation that is
/// made later revokes what was renewed with the rest, and the machine asks for it again.
#[test]
fn a_renewal_while_a_rotation_waits() {
    let mut cfg = Config::new(1, true)
        .with(AWAY, 1)
        .with(ORDER, 1)
        .with(WITHDRAW, 1)
        .with(LATE, 1)
        .with(MCRASH, 1);
    cfg.beside = Meanwhile::InSteps;
    let met = W_MEANWHILE | W_MEANWHILE_REVOKED | W_MEANWHILE_LATE | W_MEANWHILE_CROSSED;
    holds(
        "a renewal while a rotation waits",
        &cfg,
        met | W_ALREADY | W_ALREADY_LATER | W_NOT_ROTATED,
    );
}

/// The same with a new secret, two orders, crashes of both ends and any statement met at any time.
/// About 15 s, and so not run by default.
#[test]
#[ignore]
fn a_renewal_beside_every_event_of_a_rotation() {
    let mut cfg = new_secret(1, true)
        .steps(60_000_000)
        .with(AWAY, 1)
        .with(ORDER, 2)
        .with(WITHDRAW, 1)
        .with(LATE, 1)
        .with(ICRASH, 1)
        .with(MCRASH, 1)
        .meeting();
    cfg.beside = Meanwhile::InSteps;
    cfg.late_secret = true;
    holds(
        "a renewal beside every event of a rotation",
        &cfg,
        W_MEANWHILE_LATE | W_MEANWHILE_CROSSED | W_MEANWHILE_SECRET | W_LATE_SECRET,
    );
}

/// L1866, §7.10 L3116: excluded and provisioned again, a machine is given a new secret before it
/// took that provisioning in. It learns with the secret that its record holds no certified key,
/// discards its old pair and enrolls over a new one. The window that the provisioning opened stays
/// open, for a second party with the new secret too.
#[test]
fn a_new_secret_for_a_record_without_a_certified_key() {
    let cfg = new_secret(1, true)
        .posted()
        .window()
        .epochs(2)
        .with(ORDER, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1)
        .with(SECRET, 1);
    holds(
        "a new secret for a record without a certified key",
        &cfg,
        W_DISCARDED | W_NEW_FIRST | W_AGAIN | W_WINDOW | W_BETWEEN,
    );
}

/// L1927: an order that no rotation used stays through an exclusion and a provisioning again, and
/// the machine rotates the key of its new first enrollment once more.
#[test]
fn an_order_outlives_a_provisioning() {
    let mut cfg = Config::new(1, true)
        .with(ORDER, 1)
        .with(REVOKE, 2)
        .with(PROVISION, 1);
    cfg.orders_first = true;
    holds(
        "an order outlives a provisioning",
        &cfg,
        W_OUTLIVED | W_AGAIN,
    );
}

// ----- the rule that the twelfth draft added -----------------------------------------------------

/// Two machines that have learned of an order each, and a third whose revocation has filled the
/// list. A rotation of a machine that has renewed fills it again, so that the epochs go on.
fn two_rotations() -> Config {
    waiting().epochs(4).with(REVOKE, 1).with(ORDER, 2).after(&[
        Action::Order(0),
        Action::Learn(0, 0),
        Action::Order(1),
        Action::Learn(1, 1),
        Action::Revoke(Cred::new(1, 2, Key(2 * OWN))),
    ])
}

/// L1929, §7.10 L3090: two machines ask for a key rotation while the list is full, and each
/// rotation needs the rise. Each machine renews over its old key while its rotation waits, both
/// rotations are made, and no rise refuses either.
#[test]
fn two_rotations_while_the_list_is_full() {
    let mut cfg = two_rotations();
    cfg.steady = true;
    holds(
        "two rotations at a full list, renewing",
        &cfg,
        W_FORCED_ROTATION | W_BOTH_RENEWED | W_BOTH_ROTATED | W_MEANWHILE_REVOKED,
    );
}

/// The same without that renewal, which the SHOULD of L1929 allows. Each rise waits for the other
/// machine's credential at the newest epoch, and at the deadline one machine is refused though it
/// asked in time: (13). Nothing else breaks, and both rotations are made.
#[test]
fn a_machine_that_does_not_renew_meanwhile_is_refused() {
    holds_but(
        "two rotations at a full list",
        &two_rotations(),
        P13,
        W_FORCED_ROTATION | W_BOTH_WAITED | W_BOTH_ROTATED,
    );
}

// ----- the epochs in time ------------------------------------------------------------------------

/// The rules of L1846 for when the floor rises and the epoch advances, and what each is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Pace {
    /// The rotation period runs from the last advance, early or not; else from the last regular
    /// one.
    from_any: bool,
    rise: RiseWhen,
}

/// When the issuer raises the floor past an epoch that it may raise it past.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RiseWhen {
    /// "Once that period has passed, and before it advances the epoch again."
    Due,
    /// Once it has passed, but an advance of the same instant may go first.
    AfterAnAdvance,
    /// Only as it next advances the epoch, and before that.
    AtAnAdvance,
}

/// The epochs from the floor's to the newest, in time. A machine that renews at each epoch holds one
/// credential that stands for each of them, and one issued as the issuer began at its epoch serves
/// until the floor passes it.
struct Epochs {
    pace: Pace,
    /// The units of time in a rotation period: an early advance may fall on each.
    period: u8,
    /// The most epochs that a run may let stand: past it a run goes no further.
    most: usize,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Standing {
    /// For each epoch from the floor's on, the units since the issuer began to issue at it, up to
    /// one more than two periods.
    ages: Vec<u8>,
    /// The units since the rotation period began.
    since: u8,
    early: bool,
}

impl Standing {
    /// Whether the issuer may raise the floor past the lowest epoch (L1846).
    fn due(&self, period: u8) -> bool {
        self.ages.get(1).is_some_and(|age| *age >= period)
    }

    fn rise(&mut self) {
        self.ages.remove(0);
        self.early = false;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tick {
    /// A unit of time passes.
    Unit,
    /// The regular advance, at the rotation period (L1846).
    Regular,
    /// Revocations bring the list to half of its bound (L1850).
    Early,
    /// The floor rises by one epoch, a period after the next one began (L1846).
    Rise,
    /// A forced rise, to the newest epoch (L1848).
    Forced,
}

impl Model for Epochs {
    type State = Standing;
    type Action = Tick;

    fn init_states(&self) -> Vec<Standing> {
        vec![Standing {
            ages: vec![0],
            since: 0,
            early: false,
        }]
    }

    fn actions(&self, s: &Standing, out: &mut Vec<Tick>) {
        if s.ages.len() > 1 {
            out.push(Tick::Forced);
        }
        let due = s.due(self.period) && self.pace.rise != RiseWhen::AtAnAdvance;
        if due {
            out.push(Tick::Rise);
            if self.pace.rise == RiseWhen::Due {
                return;
            }
        }
        if s.since == self.period {
            out.push(Tick::Regular);
        } else if !due {
            out.push(Tick::Unit);
        }
        if !s.early {
            out.push(Tick::Early);
        }
    }

    fn next_state(&self, last: &Standing, tick: Tick) -> Option<Standing> {
        let mut s = last.clone();
        match tick {
            Tick::Unit => {
                s.since += 1;
                for age in &mut s.ages {
                    *age = (2 * self.period + 1).min(*age + 1);
                }
            }
            Tick::Regular | Tick::Early => {
                while self.pace.rise == RiseWhen::AtAnAdvance && s.due(self.period) {
                    s.rise();
                }
                s.ages.push(0);
                s.early |= tick == Tick::Early;
                if self.pace.from_any || tick == Tick::Regular {
                    s.since = 0;
                }
            }
            Tick::Rise => s.rise(),
            Tick::Forced => {
                s.ages.drain(..s.ages.len() - 1);
                s.early = false;
            }
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(THREE_EPOCHS, |_, s: &Standing| s.ages.len() <= 3),
            Property::always(TWO_PERIODS, |m: &Self, s: &Standing| {
                s.ages[0] <= 2 * m.period
            }),
            Property::sometimes("three epochs stand", |_, s: &Standing| s.ages.len() == 3),
            Property::sometimes(
                "a credential serves two periods",
                |m: &Self, s: &Standing| s.ages[0] == 2 * m.period,
            ),
        ]
    }

    fn within_boundary(&self, s: &Standing) -> bool {
        s.ages.len() <= self.most
    }
}

const THREE_EPOCHS: &str = "at most three epochs stand";
const TWO_PERIODS: &str = "no credential serves past two rotation periods";

/// What a pace breaks: [`THREE_EPOCHS`] and [`TWO_PERIODS`], with a shortest run to each. The same
/// for a period of three units of time to six.
fn breaks_at(name: &str, pace: Pace) -> (bool, bool) {
    let mut by_units = (3..=6).map(|period| paced(name, pace, period));
    let first = by_units.next().expect("a period");
    assert!(by_units.all(|b| b == first), "{name}: by the units of time");
    first
}

fn paced(name: &str, pace: Pace, period: u8) -> (bool, bool) {
    let model = Epochs {
        pace,
        period,
        most: 8,
    };
    let mut seen: HashMap<Standing, Vec<Tick>> = HashMap::new();
    let first = model.init_states().remove(0);
    seen.insert(first.clone(), Vec::new());
    let mut queue = VecDeque::from([first]);
    let (mut most, mut past) = (0, false);
    let mut actions = Vec::new();
    while let Some(s) = queue.pop_front() {
        let path = seen[&s].clone();
        if s.ages.len() > most {
            most = s.ages.len();
            if most == 4 {
                eprintln!("{name}: {most} epochs stand: {path:?}");
            }
        }
        if s.ages[0] > 2 * period && !past {
            past = true;
            eprintln!("{name}: past two periods: {path:?}");
        }
        actions.clear();
        model.actions(&s, &mut actions);
        for a in actions.drain(..) {
            let t = model.next_state(&s, a).expect("a step");
            if model.within_boundary(&t)
                && let Entry::Vacant(entry) = seen.entry(t)
            {
                queue.push_back(entry.key().clone());
                entry.insert(path.iter().copied().chain([a]).collect());
            }
        }
    }
    let checker = model.checker().spawn_bfs().join();
    assert_eq!(
        checker.discovery(THREE_EPOCHS).is_some(),
        most > 3,
        "{name}"
    );
    assert_eq!(checker.discovery(TWO_PERIODS).is_some(), past, "{name}");
    for reached in ["three epochs stand", "a credential serves two periods"] {
        assert!(checker.discovery(reached).is_some(), "{name}: {reached}");
    }
    eprintln!(
        "{name}: a period of {period} units: at most {most} epochs, {} states",
        seen.len()
    );
    (most > 3, past)
}

/// L1846, L1593, §7.10 L3173 and Appendix A's 60 days: with the period counted from the last
/// advance, early or not, and the floor raised once that is due and before the next advance, at
/// most three epochs stand and no credential serves past two rotation periods. Both bounds are
/// reached.
#[test]
fn three_epochs_and_two_periods() {
    let pace = Pace {
        from_any: true,
        rise: RiseWhen::Due,
    };
    assert_eq!(breaks_at("the rules of L1846", pace), (false, false));
}

// ----- the faults --------------------------------------------------------------------------------

fn one() -> Config {
    Config::new(1, true)
}

/// L1883, L1937, §6.4.1 L1577: the issuer answers before it stores, and crashes between the two.
/// It forgets a credential that it gave out, and certifies a second key.
#[test]
fn fault_an_answer_before_it_is_durable() {
    let cfg = Config::new(1, false)
        .with(ICRASH, 1)
        .with(SECRET, 1)
        .faulty(Fault::AnswerBeforeStore);
    fails("an answer before it is durable", &cfg, P1 | P4 | P6 | P9A);
}

/// §7.10 L3138: a transition stored in two parts, each of the four halves that the case names.
#[test]
fn fault_a_torn_transition() {
    for (part, what) in [
        "a revocation without the new key",
        "a new key without the revocation",
        "a credential over the new key with the order unused",
        "an order used with no new key",
    ]
    .into_iter()
    .enumerate()
    {
        let cfg = one()
            .with(ORDER, 1)
            .with(ICRASH, 1)
            .faulty(Fault::TornTransition(part as u8));
        fails(what, &cfg, P4 | P11);
    }
}

/// L1846: a floor compared by its epoch first. A second statement of one epoch is ignored, or an
/// older one replaces it.
#[test]
fn fault_a_floor_compared_by_its_epoch_first() {
    for (equal_replaces, bits) in [(false, P3C), (true, P3 | P3C)] {
        let cfg = Config::new(2, true)
            .apart()
            .epochs(2)
            .with(REVOKE, 1)
            .meeting()
            .faulty(Fault::EpochFirst { equal_replaces });
        fails(
            &format!("a floor by its epoch, equal replaces {equal_replaces}"),
            &cfg,
            bits,
        );
    }
}

/// L1846, §7.10 L3181: a crash between the sequence and the revocations.
#[test]
fn fault_a_floor_installed_in_two_steps() {
    let cfg = Config::new(2, true)
        .apart()
        .epochs(1)
        .with(REVOKE, 1)
        .with(MCRASH, 1)
        .meeting()
        .faulty(Fault::InstallInTwoSteps);
    fails("a floor in two steps", &cfg, P3C);
}

/// L1921, §7.10 L3114.
#[test]
fn fault_a_renewal_over_another_key() {
    let cfg = one().with(OTHER, 1).faulty(Fault::RenewalOverAnotherKey);
    fails("a renewal over another key", &cfg, P1);
}

/// L1887, L1916, §7.10 L3084: a renewal under a credential that has fallen below the floor.
#[test]
fn fault_a_renewal_under_a_refused_credential() {
    let cfg = one()
        .with(KEY, 1)
        .with(AWAY, 1)
        .faulty(Fault::RenewalUnderARefused);
    fails("a renewal under a refused credential", &cfg, P14);
}

/// L1881, §7.10 L3204: with the rule of the certified key alone, a machine provisioned again beside
/// its old credential is one identity with two keys. Where the issuer provisions it only once none
/// stands (L1892), the rule of one holder follows from the other rules, and its absence shows in
/// no state: it guards a record that breaks one of them.
#[test]
fn fault_an_enrollment_without_the_rule_of_one_holder() {
    let cfg = |beside| {
        one()
            .with(AWAY, 1)
            .with(DISABLE, 1)
            .with(PROVISION, 1)
            .with(ORDER, 1)
            .faulty(Fault::SkipOneHolder { beside })
    };
    fails("no rule of one holder", &cfg(true), P1);
    holds("no rule of one holder but L1892's", &cfg(false), W_AGAIN);
}

/// L1892, §7.10 L3094, L3226: a machine provisioned again while a credential of it stands, its
/// record disabled or one credential revoked of two. Its first enrollment is refused, and the
/// record of an honest machine is marked.
#[test]
fn fault_provisioned_again_beside_a_credential() {
    for (how, event) in [("disabled", DISABLE), ("one revoked of two", REVOKE)] {
        let cfg = one()
            .with(AWAY, 1)
            .with(event, 1)
            .with(PROVISION, 1)
            .faulty(Fault::ProvisionedBesideOne);
        holds_but(
            &format!("provisioned again beside a credential, {how}"),
            &cfg,
            P7R | P9B,
            W_AGAIN,
        );
    }
}

/// L1880, §7.10 L3102: with the rule of one holder alone, a secret takes the identity at a lapse.
#[test]
fn fault_an_enrollment_without_the_rule_of_the_certified_key() {
    let cfg = one()
        .with(SECRET, 1)
        .with(AWAY, 1)
        .faulty(Fault::SkipCertifiedKey);
    fails("no rule of the certified key", &cfg, P6);
}

/// L1937: a credential of the epoch before stays, over the replaced key.
#[test]
fn fault_a_rotation_that_revokes_the_current_epoch_only() {
    let cfg = one().with(ORDER, 1).faulty(Fault::RevokeCurrentOnly);
    fails("only the current epoch revoked", &cfg, P1 | P11);
}

/// L1927, L1932, §7.10 L3130: an order that a rotation has used rotates again; one that was
/// withdrawn, or that names another machine, rotates.
#[test]
fn fault_an_order_that_does_not_serve() {
    let cfg = one().with(ORDER, 1).faulty(Fault::OrderUsedTwice);
    fails("an order used twice", &cfg, P5);
    let cfg = one()
        .with(ORDER, 1)
        .with(WITHDRAW, 1)
        .faulty(Fault::AnyOrder);
    fails("a withdrawn order", &cfg, P5);
    let cfg = Config::new(2, true)
        .swift()
        .epochs(1)
        .with(ORDER, 1)
        .with(KEY, 1)
        .with(SECRET, 1)
        .faulty(Fault::AnyOrder);
    fails("an order of another machine", &cfg, P5);
}

/// L1931: a repeated rotation is refused and not answered, because its old key is certified no
/// more; or because the issuer drops a used order when the floor passes its rotation.
#[test]
fn fault_a_repeated_rotation_refused() {
    let cfg = one().with(ORDER, 1).faulty(Fault::RepeatRefused);
    fails("a repeated rotation refused", &cfg, P5 | P7 | P9B);
    let cfg = one()
        .with(ORDER, 1)
        .with(AWAY, 1)
        .faulty(Fault::UsedOrdersForgotten);
    fails("a used order forgotten", &cfg, P5 | P7 | P9B);
}

/// A second party that may take the secret of any provisioning, and a private key.
fn keyed(machines: usize, enrolled: bool) -> Config {
    Config::new(machines, enrolled)
        .window()
        .with(KEY, 1)
        .with(SECRET, 1)
}

/// L1880, §7.10 L3114, L3224: a first enrollment over a key that the issuer has certified before. A
/// replaced key is certified for another machine, and an excluded machine's old key again under
/// its new number.
#[test]
fn fault_a_first_enrollment_over_a_key_certified_before() {
    let cfg = keyed(2, false).epochs(1).with(ORDER, 1);
    let cfg = cfg.faulty(Fault::FirstOverAnyKey);
    fails(
        "a replaced key certified for another machine",
        &cfg,
        P2 | P2C,
    );
    let cfg = keyed(1, true).with(REVOKE, 1).with(PROVISION, 1);
    let cfg = cfg.faulty(Fault::FirstOverAnyKey);
    fails("an excluded machine's old key certified again", &cfg, P2B);
}

/// L1932, §7.10 L3215: a rotation to a key that was certified before: the replaced one.
#[test]
fn fault_a_rotation_to_a_key_certified_before() {
    let cfg = one()
        .swift()
        .epochs(1)
        .with(KEY, 2)
        .with(SECRET, 1)
        .with(ORDER, 2)
        .faulty(Fault::RotationToAnyKey);
    fails("a rotation to a replaced key", &cfg, P2);
}

/// L1864, L1594: an issuer that keeps no digest once a key's credentials have fallen, and one that
/// keeps those of the replaced keys alone, which are not every key that it certified.
#[test]
fn fault_certified_keys_forgotten() {
    let cfg = keyed(2, false).epochs(1).with(ORDER, 1);
    let cfg = cfg.faulty(Fault::KeysForgotten {
        but_replaced: false,
    });
    fails("the digests forgotten", &cfg, P2);
    let cfg = keyed(1, true).with(REVOKE, 1).with(PROVISION, 1);
    let cfg = cfg.faulty(Fault::KeysForgotten { but_replaced: true });
    fails("the replaced keys' digests alone", &cfg, P2B);
}

/// L1929, L1939, §7.10 L3131: a machine that draws a third key for the repeat of a request whose
/// answer was lost.
#[test]
fn fault_a_third_key_for_a_repeat() {
    let cfg = one().with(ORDER, 1).faulty(Fault::ThirdKey);
    fails("a third key for a repeat", &cfg, P7 | P9B);
}

/// L1938: a machine that destroys its old key before the answer cannot sign the repeat.
#[test]
fn fault_the_old_key_destroyed_before_the_answer() {
    let cfg = one().with(ORDER, 1).faulty(Fault::OldKeyDestroyed);
    fails("the old key destroyed", &cfg, P7);
}

/// L1870: a first key pair that is not durable before the machine asks.
#[test]
fn fault_a_first_key_not_stored() {
    let cfg = Config::new(1, false)
        .with(MCRASH, 1)
        .faulty(Fault::FirstKeyNotStored);
    fails("a first key not stored", &cfg, P7 | P9B);
}

/// L1929, L1939, §7.10 L3227: a key rotation whose new key pair is stored without its order. After
/// a crash between the request and the answer the machine holds both key pairs and cannot ask
/// again. Where its rotation committed, all that it may ask for is over its old key: it is locked
/// out, and marks its record.
#[test]
fn fault_a_key_pair_stored_without_its_order() {
    let cfg = one()
        .with(ORDER, 1)
        .with(MCRASH, 1)
        .faulty(Fault::OrderNotStored);
    fails("a key pair stored without its order", &cfg, P7 | P9B);
}

/// L1929: a machine that takes the answer of a renewal for that of its rotation, and drops the new
/// key pair and the order. Where the rotation is made, it is locked out, and marks its record.
#[test]
fn fault_a_renewal_that_ends_a_rotation() {
    let mut cfg = one().with(ORDER, 1).faulty(Fault::RenewalEndsRotation);
    cfg.beside = Meanwhile::InSteps;
    fails("a renewal that ends a rotation", &cfg, P7 | P9B);
}

/// L1868, §7.10 L3084: a machine with an old floor, by which its credential stands, whose opening
/// the issuer refuses. A refusal sends nothing, so one that waits for a newer floor is locked out.
#[test]
fn fault_a_machine_that_waits_where_the_issuer_refuses_it() {
    let cfg = one().with(AWAY, 1).faulty(Fault::WaitsWhereRefused);
    fails("a machine that waits where it is refused", &cfg, P7);
}

/// L1939, §7.10 L3137: a machine that takes the refusal of its old credential as proof that its
/// rotation was made.
#[test]
fn fault_a_refusal_taken_as_proof() {
    let cfg = one()
        .with(ORDER, 1)
        .with(AWAY, 1)
        .meeting()
        .faulty(Fault::RefusalAsProof);
    fails("a refusal taken as proof", &cfg, P7 | P9B);
}

/// L1862: provisioned again, a machine discards the key pair of a rotation under way too.
#[test]
fn fault_a_rotation_kept_over_a_provisioning() {
    let cfg = one()
        .with(ORDER, 1)
        .with(REVOKE, 1)
        .with(PROVISION, 1)
        .faulty(Fault::PendingKept);
    fails("a rotation kept over a provisioning", &cfg, P7 | P9B);
}

/// L1892, §7.10 L3100.
#[test]
fn fault_an_exclusion_that_leaves_the_record_enabled() {
    let cfg = one().with(REVOKE, 1).faulty(Fault::ExclusionLeavesEnabled);
    fails("an exclusion that leaves the record enabled", &cfg, P10);
}

/// L1846, §7.10 L3172, L3228: a machine that refuses a statement of a higher epoch because it lists
/// a revocation of an earlier one no more. A correct issuer's rise locks it out.
#[test]
fn fault_a_machine_that_refuses_every_omission() {
    let cfg = carrying().faulty(Fault::RefusesAnyOmission);
    holds_but("every omission refused", &cfg, P3C | P7, 0);
}

/// L1846, §7.10 L3172: an issuer that withdraws a revocation. Where the epoch stands a machine
/// refuses the statement, and one that does not judge takes the revoked credential back. Where the
/// epoch rises no machine can tell: a withdrawal of that step is taken in, and so is an earlier one
/// that was refused. The duty is the issuer's alone.
#[test]
fn fault_a_revocation_withdrawn() {
    for (rise, judged, epochs, but) in [
        (false, true, 1, P3C),
        (false, false, 1, P3),
        (false, true, 2, P3 | P3C | P7),
        (true, true, 2, P3),
    ] {
        let cfg = carrying().epochs(epochs);
        let cfg = cfg.faulty(Fault::Withdraws { rise, judged });
        holds_but(
            &format!("a revocation withdrawn, at a rise {rise}, judged {judged}, epochs {epochs}"),
            &cfg,
            but,
            0,
        );
    }
}

/// L1846, L2033, §7.10 L3172, L3229: a floor statement that drops a retired suite. A machine that
/// met the statement which retired it refuses this one, and stays behind; one that did not meet it
/// accepts the suite again, as every machine does that does not judge.
#[test]
fn fault_a_retired_suite_dropped() {
    for (judged, but) in [(true, P3S | P3C | P7), (false, P3S)] {
        let cfg = carrying().faulty(Fault::SuiteDropped { judged });
        holds_but(
            &format!("a retired suite dropped, judged {judged}"),
            &cfg,
            but,
            W_RETIRED,
        );
    }
}

/// L1846: a regular advance before the floor has risen, in the machines' own model.
#[test]
fn fault_an_advance_before_the_rise() {
    let cfg = one().epochs(4).faulty(Fault::AdvanceBeforeTheRise);
    fails("an advance before the rise", &cfg, P15);
}

/// §7.10 L3230: a floor that rises only when the issuer next advances the epoch. After an early
/// advance a credential serves past two rotation periods; three epochs stay the most.
#[test]
fn fault_a_floor_that_rises_at_an_advance_alone() {
    let pace = Pace {
        from_any: true,
        rise: RiseWhen::AtAnAdvance,
    };
    let broken = breaks_at("a floor that rises at an advance alone", pace);
    assert_eq!(broken, (false, true));
}

/// §7.10 L3231: a rotation period counted from a regular advance alone. After an early advance more
/// than three epochs stand, two more than the units of time in a period, so that nothing bounds
/// them but how soon one early advance may follow another; no credential serves past two periods.
#[test]
fn fault_a_period_from_a_regular_advance_alone() {
    let pace = Pace {
        from_any: false,
        rise: RiseWhen::Due,
    };
    let broken = breaks_at("a period from a regular advance alone", pace);
    assert_eq!(broken, (true, false));
}

/// L1846's third rule, that a due rise goes before the next advance, is needed for the count too.
#[test]
fn fault_a_due_rise_after_an_advance() {
    let pace = Pace {
        from_any: true,
        rise: RiseWhen::AfterAnAdvance,
    };
    let broken = breaks_at("a due rise after an advance", pace);
    assert_eq!(broken, (true, false));
}

/// L1846: the floor raised before a rotation period has passed.
#[test]
fn fault_a_rise_before_a_period() {
    fails(
        "a rise before a period",
        &one().faulty(Fault::RiseEarly),
        P13,
    );
}

/// L1848, §7.10 L3088, L3095: a forced rise, by a revocation and by a key rotation, without the
/// issue at the newest epoch to the machines in reach.
#[test]
fn fault_a_forced_rise_without_the_issue() {
    for (how, revoke, order) in [("a revocation", 2, 0), ("a key rotation", 1, 1)] {
        let cfg = Config::new(3, true)
            .swift()
            .bound(1)
            .with(REVOKE, revoke)
            .with(ORDER, order)
            .faulty(Fault::ForcedAtOnce);
        fails(&format!("a forced rise at once, by {how}"), &cfg, P13);
    }
}

/// L1848, §7.10 L3089: an issuer that waits without end for a machine in reach that does not ask.
/// The revocation that needs the rise is never signed, nor the key rotation that needs it made.
#[test]
fn fault_a_forced_rise_that_waits_without_end() {
    let cfg = waiting().with(MASTER, 1).with(ORDER, 1);
    let cfg = cfg.faulty(Fault::WaitsWithoutEnd);
    holds_but("a revocation that waits without end", &cfg, P17, W_WAITED);
    let cfg = waiting().with(REVOKE, 1).with(QUIET, 1).with(ORDER, 1);
    let cfg = cfg.faulty(Fault::WaitsWithoutEnd);
    holds_but("a rotation that waits without end", &cfg, P17, W_WAITED);
}

/// L1850: the issuer leaves the early advance out where the newest epoch is ahead of the floor.
/// Revocations at that epoch then fill the list, and the forced rise to it drops none of them.
#[test]
fn fault_no_early_advance_ahead_of_the_floor() {
    let cfg = Config::new(3, true)
        .swift()
        .bound(2)
        .with(REVOKE, 3)
        .faulty(Fault::NoAdvanceAhead);
    fails("no early advance ahead of the floor", &cfg, P12);
}

/// L1871, L1930, §7.10 L3129: the issuer judges a rotation by its two signatures alone.
#[test]
fn fault_a_rotation_on_the_keys_alone() {
    let cfg = one().with(KEY, 1).with(ORDER, 1).faulty(Fault::NoCode);
    fails("a rotation on the keys alone", &cfg, P6K);
}

/// L1878, §7.10 L3097: the issuer takes the secret of the number that a request names.
#[test]
fn fault_the_secret_of_an_earlier_number() {
    let cfg = one()
        .with(SECRET, 1)
        .with(REVOKE, 1)
        .with(PROVISION, 1)
        .faulty(Fault::AnyNumber);
    fails("the secret of an earlier number", &cfg, P6);
    let cfg = new_secret(1, true)
        .with(ORDER, 1)
        .with(SECRET, 1)
        .with(KEY, 1)
        .faulty(Fault::AnyNumber);
    fails("the old secret taken after a new one", &cfg, P6K);
}

/// L1880, §7.10 L3116, L3225: a first enrollment decided by the provisioning number of the request,
/// and not by whether the record holds a certified key. After a new secret, a copy of it takes the
/// identity at a lapse.
#[test]
fn fault_a_first_enrollment_by_the_number() {
    let cfg = new_secret(1, true)
        .with(AWAY, 1)
        .with(SECRET, 1)
        .faulty(Fault::FirstByNumber);
    fails("a first enrollment by the number", &cfg, P6 | P7 | P9B);
}

/// L1866, L1916, §7.10 L3116: a new secret that clears the certified key, as provisioning again
/// does. The machine cannot renew, for the record holds no key; it falls below the floor, and its
/// enrollment names a key that was certified before.
#[test]
fn fault_a_new_secret_that_clears_the_certified_key() {
    let cfg = new_secret(1, true)
        .with(AWAY, 1)
        .faulty(Fault::NewSecretClearsKey);
    fails(
        "a new secret that clears the certified key",
        &cfg,
        P7 | P9B | P13,
    );
}

/// L1866: a machine that is not told with its new secret whether its record holds a certified key.
/// If it always keeps its key pair, one that was provisioned again and had not learned it asks over
/// its old key, and if it always discards it, one that is enrolled asks over a new one. Either is
/// refused for good, and an honest machine's record is marked.
#[test]
fn fault_a_new_secret_that_does_not_say() {
    let cfg = new_secret(1, true)
        .posted()
        .with(REVOKE, 1)
        .with(PROVISION, 1)
        .faulty(Fault::NewSecretBlind { keeps: true });
    fails("an old key pair kept", &cfg, P7 | P9B);
    let cfg = new_secret(1, true).faulty(Fault::NewSecretBlind { keeps: false });
    fails("a certified key pair discarded", &cfg, P7 | P9B);
}

/// L1877, §7.10 L3098: a recorded request of an honest machine is judged on another connection.
#[test]
fn fault_a_request_of_another_connection() {
    let cfg = one()
        .with(REPLAY, 1)
        .with(ORDER, 1)
        .with(AWAY, 1)
        .faulty(Fault::NoBinding);
    fails("a request of another connection", &cfg, P9B);
}

/// L1910–L1912: a mark not set, one that does not survive a restart, and one that changes what the
/// issuer grants, by which a secret alone locks the machine out.
#[test]
fn fault_the_contested_mark() {
    let cfg = one().with(SECRET, 1).faulty(Fault::NoMark);
    fails("no mark", &cfg, P9A);
    let cfg = one()
        .with(SECRET, 1)
        .with(ICRASH, 1)
        .faulty(Fault::MarkVolatile);
    fails("a mark lost at a restart", &cfg, P9A);
    let cfg = one()
        .with(SECRET, 1)
        .with(AWAY, 1)
        .faulty(Fault::MarkRefuses);
    fails("a mark that refuses", &cfg, P7);
}

/// L1971, L1975, L1976, §7.10 L3180: a channel kept because only the peer's credential is checked;
/// one kept because the machine checks its newest credential and not the one that opened it; a
/// record acted on that had arrived before its channel was closed; and an opening judged under the
/// floor held before it.
#[test]
fn fault_a_channel_kept() {
    let two = |fault| {
        Config::new(2, true)
            .swift()
            .epochs(1)
            .with(REVOKE, 1)
            .with(OPEN, 1)
            .with(SEND, 1)
            .meeting()
            .faulty(fault)
    };
    fails("only the peer's credential", &two(Fault::OnlyThePeer), P8);
    fails("an unread record acted on", &two(Fault::UnreadKept), P8);
    let renewed = two(Fault::OwnNewest).epochs(2).with(REVOKE, 0);
    fails("the newest credential checked", &renewed, P8);
    let mut third = two(Fault::JudgedBeforeInstalled);
    third.machines = 3;
    fails("judged before the floor is installed", &third, P8);
}

/// L1971, §7.10 L3047, L3222; R9.4: an initiator whose proof names the responder's credential. It
/// sends that proof first. Knowing nothing of the peer it can open no first channel; and where it
/// names the credential that it knew, it can open none once the peer has renewed.
#[test]
fn fault_an_initiator_that_names_the_responder() {
    for (name, known) in [
        ("no first channel to a peer", false),
        ("no channel after the peer renews", true),
    ] {
        let cfg = Config::new(2, true)
            .swift()
            .epochs(2)
            .with(OPEN, 1)
            .faulty(Fault::InitiatorNamesPeer { known });
        fails(name, &cfg, P16);
    }
}
