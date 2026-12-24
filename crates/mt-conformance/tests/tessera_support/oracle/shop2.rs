//! The operation specification `shop-2` of `tessera/docs/history-format.md` (TM5's staging cases;
//! slice 5j), and what the oracle knows of the objects that a history's homes publish, in every
//! group of the history (version 4, 'Several groups').
//!
//! **Shelves.** A `shop-2` publication freezes a graph of shelves and publishes it deeply
//! immutable (§1.1.3). The graph's shape follows from the request's selector and arguments, which
//! its completion records, so the oracle computes the value of every object of it from the
//! publishing home's log ([`World`]), whichever home and group reads it: "a read of another home's
//! object, staged deeply immutable, has the value its publishing completion gave it, in whichever
//! group" (the format, 'Several groups'). The format leaves open how many objects a graph
//! publishes beside its root and which OID each takes. The oracle knows the root's OID from the
//! publication's result, and another object's only from a later result that names it
//! (`firstOf:`, or a rejection naming it), which binds the object to that OID ([`NodeKey`]); it
//! never assumes one, and an object has one OID (§1.1.1). A holder of `publishHolderOf: x` (slice
//! 5j's second round) holds a new list of the same references as `x`'s contents: its entries are
//! the objects of `x`'s graph, of `x`'s home, whose OIDs bind as theirs do; a link of
//! `publishLink:holding:` holds its referent, an object already published, as a holder of
//! `publishShelfHolding:` does.
//!
//! **Reads.** An object of the turn's own home is read from the home's state at the serialization
//! point (§1.2 rule 5: "the home's own state at the serialization point"). One of another home is
//! decided as §1.1.4's table, §1.1.3 and §1.2's rules 2, 5 and 7 state, from what the request
//! declared and what staging found ([`Oracle::access`]): undeclared, `UndeclaredRead` (9); declared
//! and found mutable, `CrossHomeTransaction` (3) when sent to, its flag `false` when tested; deeply
//! immutable, its value when declared for reading (a declaration covers the closure, rule 2),
//! `UndeclaredRead` when read under a declaration for testing alone, its flag `true` when tested,
//! `ImmutabilityViolation` (4) when stored into; nothing published, `NotYetPublished` or
//! `ObjectGone` (10, 11), which the object's home's log decides. What staging found of a published
//! object is fixed by its home's log: a home's root and what its creation, `stock:count:`,
//! `keepNewShelf` and version 12's `keepItems:` publish are mutable, what a publication of `shop-1`
//! or `shop-2` publishes is deeply immutable (the format, 'Mutable and deeply immutable'). Whether
//! staging found it published at all is the one thing the history does not show: the oracle takes
//! the recorded `NotYetPublished` or `ObjectGone` that names the object as that claim and decides
//! it from the home's log, and otherwise requires the publication in the log, before the turn's
//! entry where the two homes share a group.
//!
//! **`republish:`** (version 6) sends `publishDeeplyImmutable` to an object, which needs its flag
//! and nothing else (§1.1.3 'No in-place conversion', 'The same in every home'): it is decided as
//! the flag test is, the receiver answered unchanged where it is deeply immutable and
//! `ImmutabilityViolation` where it is published mutable, in the home and in another alike.
//!
//! **Version 12's requests.** `countOf: label` answers the label's count as `shop-1`'s query does,
//! an absent label an application failure; `enqueueMany: n`, 0 ≤ `n` ≤ 16, enqueues the
//! instructions 1 to `n`; `keepItems: c` publishes a list and its `c` items, all mutable, which the
//! root holds and no operation reads. None of them is a request before version 12.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use super::super::history::{
    Binding, Body, Declared, DeclaredKind, Entry, History, Key, Oid, Outcome, Query, Record, Value,
};
use super::{
    COUNT_OF, Check, ENQUEUE_MANY, HomeFacts, KEEP_ITEMS, MOST_EFFECTS, Oracle, QueryOutcome,
    RequestOutcome, Reserved, Sent, State, covered, describe, home_of, ids_of,
};

/// An object of a publication's graph: its home, the revision of the transition that published
/// it, and its path from the graph's root (`[]` the root; `i` ≥ 1 the `i`th entry of a list of
/// contents; 0 the shelf that a shelf holds as its contents).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct NodeKey {
    pub home: u64,
    pub revision: u64,
    pub path: Vec<u32>,
}

impl fmt::Display for NodeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            write!(
                f,
                "the root of the graph that home {} published at revision {}",
                self.home, self.revision
            )
        } else {
            write!(
                f,
                "the object at {:?} of the graph that home {} published at revision {}",
                self.path, self.home, self.revision
            )
        }
    }
}

/// An object that a turn reaches: one of a graph, or one that a reference names by its OID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Node(NodeKey),
    Oid(Oid),
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Node(n) => write!(f, "{n}"),
            Target::Oid(o) => write!(f, "OID {o}"),
        }
    }
}

/// `shop-2`'s `kept`: nil at the opening, an object (a reference `keep:` stored, an object
/// `keepFirstOf:` reached, a shelf `publishMarkedShelf` or `keepNewShelf` made), another value
/// `keep:` stored, or an object of a graph that `keepFirstOf:` reached where the oracle could not
/// tell which (the format leaves open which OID each object of a graph takes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    Nil,
    Obj(Target),
    Value(Value),
    Unknown,
    /// The kept shelf of the home's own (`keepNewShelf`'s, mutable), its label relabelled by
    /// `relabelKept`.
    Relabelled(Target),
}

/// A shelf's value: its label, an Integer or a String, and its contents.
struct Shelf {
    label: Value,
    contents: Contents,
}

enum Contents {
    Nil,
    /// A byte string of that many zero bytes.
    Zeros(usize),
    Obj(Target),
    List(Vec<Member>),
    /// A value `publishShelfHolding:` was given that is not a reference.
    Value(Value),
}

enum Member {
    Obj(Target),
    Zeros(usize),
}

impl Shelf {
    /// The objects the shelf references, which a declaration of it for reading covers (§1.2 rule
    /// 2) where it is deeply immutable.
    fn children(&self) -> Vec<Target> {
        match &self.contents {
            Contents::Obj(t) => vec![t.clone()],
            Contents::List(members) => members
                .iter()
                .filter_map(|m| match m {
                    Member::Obj(t) => Some(t.clone()),
                    Member::Zeros(_) => None,
                })
                .collect(),
            Contents::Nil | Contents::Zeros(_) | Contents::Value(_) => Vec::new(),
        }
    }
}

/// The selectors of `shop-2` whose transition publishes a graph of shelves, deeply immutable,
/// whose root its result names; and `keepNewShelf`, whose one new shelf is mutable.
const SHELVES: &[&str] = &[
    "publishCatalogue:of:",
    "publishChainOf:",
    "publishBlob:",
    "publishShelfHolding:",
    "publishLink:holding:",
    "publishLeaves:",
    "publishHolderOf:",
    "publishMarkedShelf",
    "keepNewShelf",
];

/// The publications of `shop-1` and `shop-2`, whose objects are deeply immutable (§1.1.3; the
/// format, 'Mutable and deeply immutable').
const PUBLICATIONS: &[&str] = &[
    "publishNew:count:",
    "publishPriceList:of:",
    "publishCatalogue:of:",
    "publishChainOf:",
    "publishBlob:",
    "publishShelfHolding:",
    "publishLink:holding:",
    "publishLeaves:",
    "publishHolderOf:",
    "publishMarkedShelf",
];

/// The flag of what a committed request of the home's operation specification publishes: deeply
/// immutable for a publication, mutable for `stock:count:` (the map's representation),
/// `keepNewShelf` and version 12's `keepItems:`, unknown otherwise.
fn flag_of(operations: &str, selector: &str) -> Option<bool> {
    match operations {
        "shop-1" | "shop-2" if PUBLICATIONS.contains(&selector) => Some(true),
        "shop-1" | "shop-2" if matches!(selector, "stock:count:" | "keepNewShelf") => Some(false),
        "shop-2" if selector == KEEP_ITEMS => Some(false),
        _ => None,
    }
}

/// Whether a committed `shop-2` request may publish: the publications, `stock:count:` and
/// `keepNewShelf`, whose publications the format leaves open, and version 12's `keepItems:`. Every
/// other request publishes nothing.
pub(super) fn may_publish(selector: &str) -> bool {
    PUBLICATIONS.contains(&selector)
        || matches!(selector, "stock:count:" | "keepNewShelf" | KEEP_ITEMS)
}

/// The `shop-2` requests that allocate nothing (§1.1.1, §2.5: never refused with
/// `AllocationExhausted`): its reads and flag tests, which store nothing, and version 6's
/// `republish:`, which publishes nothing (§1.1.3: it answers its receiver unchanged or aborts).
/// Whether a store into `kept` or a label allocates, the format leaves open. Version 12's
/// `countOf:` and `enqueueMany: 0` are [`Oracle::allocates_nothing`]'s.
pub(super) const ALLOCATE_NOTHING: &[&str] = &[
    "labelOf:",
    "sumOfLabelsIn:",
    "firstOf:",
    "sumAlong:",
    "isImmutable:",
    "republish:",
    "countAt:of:",
    "testIfMarked:",
    "labelOfKept",
    "keptLabelsAnd:",
    "sumOfKept",
    "isKeptImmutable",
    "countOfKept:",
];

/// A transition that published objects, as a reader at any home needs it.
pub(super) struct Publication {
    pub selector: String,
    pub args: Vec<Value>,
    pub published: Vec<Oid>,
    /// The OID of the graph's root: the result's, where it names one of `published`; for
    /// `keepNewShelf` the one OID it publishes, if it publishes one.
    pub root: Option<Oid>,
    /// Deeply immutable (`Some(true)`), mutable (`Some(false)`), or of an operation the oracle
    /// does not know (`None`).
    pub immutable: Option<bool>,
    pub index: u64,
    pub group: Option<u64>,
}

/// What every home's log shows, for the oracle of each home: its entries and blocks
/// ([`HomeFacts`], for a rejection naming it, TM5's slice 5e2), and what its transitions published
/// (slice 5j).
#[derive(Default)]
pub(super) struct World {
    pub homes: BTreeMap<u64, HomeFacts>,
    /// Each listed home's operation specification and group (`None` in version 3).
    pub specs: HashMap<u64, (String, Option<u64>)>,
    /// The transitions that published objects, by home and revision.
    pub pubs: HashMap<(u64, u64), Publication>,
    /// The home and revision of the transition that first published each OID.
    pub publisher: HashMap<Oid, (u64, u64)>,
    /// Each published OID's flag, as [`Publication::immutable`] gives it (a home's creation:
    /// mutable).
    pub flags: HashMap<Oid, Option<bool>>,
    /// The roots of the graphs and the kept shelves, by OID.
    pub roots: HashMap<Oid, NodeKey>,
    /// The objects of graphs that results bound to OIDs in the rounds before (`check_group`).
    pub bound: BTreeMap<NodeKey, Oid>,
    pub by_oid: HashMap<Oid, NodeKey>,
    /// The group's deliveries of keyed requests, to every home, in order of invocation
    /// ([`Sent`]: TESSERA v1.6 §2.3 L963, what arrived before what on one channel).
    pub sent: Vec<Sent>,
    /// Version 6: the ranges of OIDs that the identity authority reserved to each home, a listed
    /// home's first the header's, and the further ones, of a listed home or not, as the history's
    /// `reservation` events show them, each with its event's `seq` (the format's 'OIDs and
    /// reservations': from version 6 they resolve an OID to its home, whether or not that home's
    /// log holds the range); `None` before version 6, where a home's [`HomeFacts::ranges`] do.
    pub authority: Option<BTreeMap<u64, Vec<Reserved>>>,
    /// Version 9: what each group's log shows of its outbox, for a refusal
    /// `OutboxBacklogExceeded` (§2.4 L1030: a home's or its group's quota).
    pub outbox: super::outbox::Backlog,
}

impl World {
    pub(super) fn group_of(&self, home: u64) -> Option<u64> {
        self.specs.get(&home).and_then(|(_, g)| *g)
    }

    /// One entry of a listed home, with the OIDs it publishes.
    /// The world of one home alone in its group (version 2), from its log.
    pub(super) fn of_one_home(h: &History) -> World {
        let home = h.header.home;
        let facts = h.header.profile.oids.map(HomeFacts::reserving);
        let mut w = World {
            homes: [(home, facts.unwrap_or_default())].into(),
            specs: [(home, (h.header.operations.clone(), None))].into(),
            ..World::default()
        };
        for ev in &h.events {
            if let Body::Entry(e) = &ev.body {
                w.add(ev.seq, e, &ids_of(e).0);
            }
        }
        w
    }

    pub(super) fn add(&mut self, seq: u64, e: &Entry, published: &[Oid]) {
        let (operations, group) = self.specs.get(&e.home).cloned().unwrap_or_default();
        if let Some(f) = self.homes.get_mut(&e.home) {
            f.add(seq, e, published);
        }
        for oid in published {
            self.publisher.entry(*oid).or_insert((e.home, e.revision));
        }
        let flag = match &e.record {
            Record::HomeCreate { .. } | Record::Installation { .. } => Some(false),
            Record::MutationCompletion {
                binding,
                outcome: Outcome::Committed { result, .. },
                published,
                ..
            } => {
                let selector = binding.selector.as_str();
                let immutable = flag_of(&operations, selector);
                let root = match (selector, result) {
                    ("keepNewShelf", _) => (published.len() == 1).then(|| published[0]),
                    (_, Value::Ref { oid, .. }) if published.contains(oid) => Some(*oid),
                    _ => None,
                };
                if operations == "shop-2"
                    && SHELVES.contains(&selector)
                    && let Some(r) = root
                {
                    self.roots.entry(r).or_insert(NodeKey {
                        home: e.home,
                        revision: e.revision,
                        path: Vec::new(),
                    });
                }
                self.pubs.insert(
                    (e.home, e.revision),
                    Publication {
                        selector: binding.selector.clone(),
                        args: binding.args.clone(),
                        published: published.clone(),
                        root,
                        immutable,
                        index: e.index,
                        group,
                    },
                );
                immutable
            }
            _ => None,
        };
        for oid in published {
            self.flags.entry(*oid).or_insert(flag);
        }
    }
}

/// What a turn or a query at the home may depend on (§1.2 rules 2, 5 and 7).
pub(super) struct Turn<'t> {
    /// Its declared dependencies; none for a stale read, which stages nothing (§2.3).
    pub declared: &'t [Declared],
    /// The home revision of the state it reads: the serialization point.
    pub prior: u64,
    /// The index of its entry in its group's log, where it has one.
    pub index: Option<u64>,
    /// What its recorded rejection or failure says staging found: nothing published under the
    /// OID, at the home named (§1.2 rule 5); where it names the turn's own home for an object of
    /// no range that home holds, what a lookup at the identity authority found (TESSERA v1.6
    /// §1.2 rule 5 'The decision'), which the oracle decides from the ranges reserved.
    pub claim: Option<(Oid, u64)>,
    pub query: bool,
}

/// The OID and the home that a recorded `NotYetPublished` or `ObjectGone` names (R7).
pub(super) fn claim(reason: u32, detail: &Value) -> Option<(Oid, u64)> {
    match (reason, detail) {
        (10 | 11, Value::Array(items)) => match items.as_slice() {
            [Value::Ref { oid, .. }, Value::Int(home), _] => {
                Some((*oid, u64::try_from(*home).ok()?))
            }
            _ => None,
        },
        _ => None,
    }
}

/// How a turn depends on an object (§1.2 rule 2): it reads it (sends to it), tests its flag, or
/// stores into it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Read,
    Test,
    Store,
}

/// Why an evaluation stops before its operation's result.
pub(super) enum Stop {
    /// Rejected (in a query: fails) with the reason and the detail.
    Reject(u32, Value),
    /// Rejected naming an object whose OID no result has shown yet.
    RejectNode(u32, NodeKey),
    /// A send to an OID under which nothing is published: of the home's own, or what the recorded
    /// outcome says staging found at another home.
    Unpublished(Oid),
    /// Staging could only have found the object not published; why.
    MustBeUnpublished(String),
    MutationRequiresRequest,
    /// A failure whose answer `shop-1` leaves open.
    AnyFailure,
    Unsupported(String),
    /// The outcome rests on what the format leaves open: which object of a graph an OID that no
    /// result has named is. The recorded outcome is taken.
    Open(String),
}

/// What a turn reached: its flag, and its object of a graph where it is one.
struct Reached {
    flag: bool,
    node: Option<NodeKey>,
}

/// Where an object is: its home, the transition that published it (revision, index, group),
/// its flag, its object of a graph, its OID.
#[derive(Default)]
struct Located {
    home: Option<u64>,
    published: Option<(u64, u64, Option<u64>)>,
    flag: Option<bool>,
    node: Option<NodeKey>,
    oid: Option<Oid>,
}

/// An object, as one: its object of a graph where it is known as one, else its OID.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Norm {
    Node(NodeKey),
    Oid(Oid),
}

/// The most objects a closure is walked through.
const CLOSURE_LIMIT: usize = 1 << 16;

/// What a `shop-2` operation gives before its mapping to a request's or a query's outcome.
enum Done {
    Value(Value),
    /// A live reference to the object (`firstOf:`).
    Names(Target),
    /// The result, and what `kept` holds after.
    Kept(Value, Kept),
    /// A publication of a graph of shelves; `keep_root` stores its root in `kept`.
    Graph {
        keep_root: bool,
    },
    NewKept,
    /// A store whose result the format leaves open (`relabel:` of a mutable shelf of the home's
    /// own), and what `kept` holds after.
    Stored(Kept),
    /// Version 12's `enqueueMany:`: this many instructions, the Integers from 1.
    Enqueued(i128),
    /// Version 12's `keepItems:`: a list and this many items, mutable, which the root holds.
    KeptItems(i128),
    /// One of `shop-1`'s operations.
    ShopOne,
}

impl<'h> Oracle<'h> {
    fn bound_oid(&self, n: &NodeKey) -> Option<Oid> {
        let w = self.facts?;
        if n.path.is_empty()
            && let Some(r) = w.pubs.get(&(n.home, n.revision)).and_then(|p| p.root)
        {
            return Some(r);
        }
        self.learned
            .iter()
            .find(|(k, _, _)| k == n)
            .map(|(_, o, _)| *o)
            .or_else(|| w.bound.get(n).copied())
    }

    fn node_of(&self, o: &Oid) -> Option<NodeKey> {
        let w = self.facts?;
        w.roots
            .get(o)
            .cloned()
            .or_else(|| {
                self.learned
                    .iter()
                    .find(|(_, x, _)| x == o)
                    .map(|(k, _, _)| k.clone())
            })
            .or_else(|| w.by_oid.get(o).cloned())
    }

    fn oid_of(&self, x: &Target) -> Option<Oid> {
        match x {
            Target::Oid(o) => Some(*o),
            Target::Node(n) => self.bound_oid(n),
        }
    }

    fn norm(&self, x: &Target) -> Norm {
        match x {
            Target::Node(n) => Norm::Node(n.clone()),
            Target::Oid(o) => self.node_of(o).map_or(Norm::Oid(*o), Norm::Node),
        }
    }

    fn locate(&self, x: &Target) -> Located {
        let Some(w) = self.facts else {
            return Located::default();
        };
        match x {
            Target::Node(n) => {
                let p = w.pubs.get(&(n.home, n.revision));
                Located {
                    home: Some(n.home),
                    published: p.map(|p| (n.revision, p.index, p.group)),
                    flag: p.and_then(|p| p.immutable),
                    node: Some(n.clone()),
                    oid: self.bound_oid(n),
                }
            }
            Target::Oid(o) => match w.publisher.get(o) {
                Some(&(home, revision)) => Located {
                    home: Some(home),
                    published: w
                        .homes
                        .get(&home)
                        .and_then(|f| f.entries.get(&revision))
                        .map(|e| (revision, e.index, w.group_of(home))),
                    flag: w.flags.get(o).copied().flatten(),
                    node: self.node_of(o),
                    oid: Some(*o),
                },
                None => {
                    let named = home_of(o);
                    Located {
                        home: w.homes.contains_key(&named).then_some(named),
                        oid: Some(*o),
                        ..Located::default()
                    }
                }
            },
        }
    }

    /// The value of an object of a graph, from the request that published it (the format's
    /// `shop-2`, 'Shelves').
    fn shape(&self, n: &NodeKey) -> Option<Shelf> {
        let p = self.facts?.pubs.get(&(n.home, n.revision))?;
        let at = |path: Vec<u32>| {
            Target::Node(NodeKey {
                home: n.home,
                revision: n.revision,
                path,
            })
        };
        let int = |i: u32| Value::Int(i128::from(i));
        let text = |s: &str| Value::Str(s.into());
        let count = |v: &Value| match v {
            Value::Int(c) if *c >= 0 => u32::try_from(*c).ok(),
            _ => None,
        };
        Some(
            match (p.selector.as_str(), p.args.as_slice(), n.path.as_slice()) {
                ("publishCatalogue:of:", [c, s], path) => {
                    let (c, s) = (count(c)?, count(s)? as usize);
                    match path {
                        [] => Shelf {
                            label: text("catalogue"),
                            contents: Contents::List(
                                (1..=c).map(|i| Member::Obj(at(vec![i]))).collect(),
                            ),
                        },
                        [i] if (1..=c).contains(i) => Shelf {
                            label: int(*i),
                            contents: Contents::List(vec![
                                Member::Zeros(s),
                                Member::Obj(at(vec![*i, 2])),
                            ]),
                        },
                        [i, 2] if (1..=c).contains(i) => Shelf {
                            label: int(*i),
                            contents: Contents::Nil,
                        },
                        _ => return None,
                    }
                }
                ("publishChainOf:", [k], path) => {
                    let k = count(k)? as usize;
                    let d = path.len();
                    if d >= k || path.iter().any(|p| *p != 0) {
                        return None;
                    }
                    let mut next = path.to_vec();
                    next.push(0);
                    Shelf {
                        label: int(d as u32 + 1),
                        contents: if d + 1 < k {
                            Contents::Obj(at(next))
                        } else {
                            Contents::Nil
                        },
                    }
                }
                ("publishBlob:", [s], []) => Shelf {
                    label: text("blob"),
                    contents: Contents::Zeros(count(s)? as usize),
                },
                ("publishShelfHolding:", [x], []) => Shelf {
                    label: text("holder"),
                    contents: match x {
                        Value::Ref { oid, .. } => Contents::Obj(Target::Oid(*oid)),
                        v => Contents::Value(v.clone()),
                    },
                },
                // The format: "a shelf labelled label, an Integer, whose contents are x, nil or
                // a reference argument".
                ("publishLink:holding:", [Value::Int(label), x], []) => Shelf {
                    label: Value::Int(*label),
                    contents: match x {
                        Value::Nil => Contents::Nil,
                        Value::Ref { oid, .. } => Contents::Obj(Target::Oid(*oid)),
                        _ => return None,
                    },
                },
                // The format: "a shelf labelled "leaves" whose contents are a list of n shelves
                // labelled 1 to n, each with no contents".
                ("publishLeaves:", [k], path) => {
                    let k = count(k)?;
                    match path {
                        [] if k >= 1 => Shelf {
                            label: text("leaves"),
                            contents: Contents::List(
                                (1..=k).map(|i| Member::Obj(at(vec![i]))).collect(),
                            ),
                        },
                        [i] if (1..=k).contains(i) => Shelf {
                            label: int(*i),
                            contents: Contents::Nil,
                        },
                        _ => return None,
                    }
                }
                // The format: "a shelf labelled "holder" whose contents are a new list of the
                // same references, in the same order: the holder refers to x's entries and not
                // to x". Its entries are those of the object it was made from, through holders
                // of holders ([`Oracle::held_from`]), which is no holder, so this recurses once.
                ("publishHolderOf:", [_], []) => {
                    let from = self.held_from(n).ok()?;
                    match self.shape(&from)?.contents {
                        Contents::List(members)
                            if members.iter().all(|m| matches!(m, Member::Obj(_))) =>
                        {
                            Shelf {
                                label: text("holder"),
                                contents: Contents::List(members),
                            }
                        }
                        _ => return None,
                    }
                }
                ("publishMarkedShelf", [], []) => Shelf {
                    label: text("marked"),
                    contents: Contents::Nil,
                },
                ("keepNewShelf", [], []) => Shelf {
                    label: text("kept"),
                    contents: Contents::Nil,
                },
                _ => return None,
            },
        )
    }

    /// The object whose contents a holder of `publishHolderOf:` holds, followed through holders
    /// of holders: `n` itself where it is no such holder; `Err(Some(oid))` where an `x` is an OID
    /// of a graph that no result has named (the format leaves open which object it is),
    /// `Err(None)` where the walk ends at no object of a graph or nowhere.
    fn held_from(&self, n: &NodeKey) -> Result<NodeKey, Option<Oid>> {
        let w = self.facts.ok_or(None)?;
        let mut at = n.clone();
        for _ in 0..CLOSURE_LIMIT {
            match w.pubs.get(&(at.home, at.revision)) {
                Some(p) if at.path.is_empty() && p.selector == "publishHolderOf:" => {
                    let [Value::Ref { oid, .. }] = p.args.as_slice() else {
                        return Err(None);
                    };
                    at = match self.node_of(oid) {
                        Some(next) => next,
                        None => {
                            let x = Target::Oid(*oid);
                            return Err(self.unplaced(&x, &self.locate(&x)).then_some(*oid));
                        }
                    };
                }
                _ => return Ok(at),
            }
        }
        Err(None)
    }

    /// Whether the closure of `root`, declared for reading, holds the object `x`: everything
    /// reachable from it where it is deeply immutable, in whatever home (§1.2 rule 2).
    fn closure_holds(&self, root: &Target, x: &Norm) -> bool {
        let mut seen: HashSet<Norm> = HashSet::new();
        let mut todo = vec![root.clone()];
        while let Some(t) = todo.pop() {
            let n = self.norm(&t);
            if n == *x {
                return true;
            }
            if seen.len() >= CLOSURE_LIMIT || !seen.insert(n) {
                continue;
            }
            let at = self.locate(&t);
            if at.flag != Some(true) {
                continue;
            }
            if let Some(s) = at.node.as_ref().and_then(|node| self.shape(node)) {
                todo.extend(s.children());
            }
        }
        false
    }

    /// How the turn's request declares `x` (§1.2 rule 2): for reading where a live reference
    /// declares it for reading or it lies in the closure of one so declared; for testing where a
    /// live reference declares it for testing alone; not at all otherwise. A version reference
    /// (Phase 2) declares nothing here.
    fn coverage(&self, x: &Target, t: &Turn) -> Option<DeclaredKind> {
        let timeline = self.h.header.timeline;
        let mine = self.norm(x);
        let live: Vec<&Declared> = t
            .declared
            .iter()
            .filter(|d| d.revision.is_none() && d.timeline == timeline)
            .collect();
        let mut kind = None;
        for d in &live {
            if self.norm(&Target::Oid(d.oid)) == mine {
                if d.kind == DeclaredKind::Read {
                    return Some(DeclaredKind::Read);
                }
                kind = Some(DeclaredKind::Test);
            }
        }
        let covered = live
            .iter()
            .filter(|d| d.kind == DeclaredKind::Read)
            .any(|d| self.closure_holds(&Target::Oid(d.oid), &mine));
        if covered {
            Some(DeclaredKind::Read)
        } else {
            kind
        }
    }

    fn naming(&self, reason: u32, x: &Target) -> Stop {
        match (self.oid_of(x), x) {
            (Some(oid), _) => Stop::Reject(
                reason,
                Value::Ref {
                    oid,
                    timeline: self.h.header.timeline,
                },
            ),
            (None, Target::Node(n)) => Stop::RejectNode(reason, n.clone()),
            (None, Target::Oid(o)) => Stop::Reject(
                reason,
                Value::Ref {
                    oid: *o,
                    timeline: self.h.header.timeline,
                },
            ),
        }
    }

    /// Whether `x` is an OID that a publication of a graph published, other than the graph's
    /// root, and that no result has named: which object of the graph it is, the format leaves
    /// open.
    fn unplaced(&self, x: &Target, at: &Located) -> bool {
        let (Target::Oid(o), None, Some(w)) = (x, &at.node, self.facts) else {
            return false;
        };
        w.publisher
            .get(o)
            .and_then(|key| w.pubs.get(key))
            .is_some_and(|p| SHELVES.contains(&p.selector.as_str()))
    }

    fn open(x: &Target) -> Stop {
        Stop::Open(format!(
            "{x}, an object of a graph that no result has named, so that which object of the \
             graph it is, its value and the closures it lies in are open (the format's shop-2, \
             'Shelves')"
        ))
    }

    fn no_flag(x: &Target) -> Stop {
        Stop::Unsupported(format!(
            "{x}, published by an operation whose objects' flag the oracle does not know"
        ))
    }

    /// A turn's or a query's dependency on `x` (§1.1.4's table; §1.1.3 'The flag test reads no
    /// state', 'The frozen graph must be closed over immutable objects'; §1.2 rules 2, 5 and 7):
    /// an object of the home's own is reached in its state at the serialization point, one of
    /// another home as staging found it, which its home's log fixes.
    fn access(&self, x: &Target, mode: Mode, t: &Turn) -> Result<Reached, Stop> {
        let here = self.h.header.home;
        let at = self.locate(x);
        if at.home == Some(here) {
            let published = match x {
                Target::Node(n) => n.revision <= t.prior,
                Target::Oid(o) => self.published_at(o, t.prior),
            };
            if !published {
                return Err(match at.oid {
                    Some(o) => Stop::Unpublished(o),
                    None => Stop::Unsupported(format!(
                        "{x}, not yet published at the serialization point"
                    )),
                });
            }
            let flag = at.flag.ok_or_else(|| Self::no_flag(x))?;
            if mode == Mode::Store && (t.query || flag) {
                return Err(if t.query {
                    Stop::MutationRequiresRequest
                } else {
                    self.naming(4, x)
                });
            }
            return Ok(Reached {
                flag,
                node: at.node,
            });
        }
        let Some(kind) = self.coverage(x, t) else {
            return Err(if self.unplaced(x, &at) {
                Self::open(x)
            } else {
                self.naming(9, x)
            });
        };
        if let (Some((c, _)), Some(o)) = (t.claim, at.oid)
            && c == o
        {
            return Err(Stop::Unpublished(o));
        }
        let Some(home) = at.home else {
            return Err(Stop::Unsupported(format!(
                "{x}, of home {}, which the history does not hold: what staging found of it \
                 rests on that home's log",
                at.oid.map(|o| home_of(&o)).unwrap_or_default()
            )));
        };
        let Some((_, index, group)) = at.published else {
            return Err(Stop::MustBeUnpublished(format!(
                "the turn reaches {x}, under which home {home}'s log publishes nothing"
            )));
        };
        if group == self.group
            && let Some(i) = t.index
            && index >= i
        {
            return Err(Stop::MustBeUnpublished(format!(
                "the turn at index {i} reaches {x}, which home {home} publishes at index {index} \
                 of their group's log, after it: staging fetches it from a supplier whose \
                 applied prefix holds its publication (§1.2 rule 4)"
            )));
        }
        let flag = at.flag.ok_or_else(|| Self::no_flag(x))?;
        match (mode, flag, kind) {
            (Mode::Test, _, _) => Ok(Reached {
                flag,
                node: at.node,
            }),
            (_, false, _) => Err(self.naming(3, x)),
            (_, true, DeclaredKind::Test) => Err(self.naming(9, x)),
            (Mode::Store, true, DeclaredKind::Read) => Err(if t.query {
                Stop::MutationRequiresRequest
            } else {
                self.naming(4, x)
            }),
            (Mode::Read, true, DeclaredKind::Read) => Ok(Reached {
                flag,
                node: at.node,
            }),
        }
    }

    fn shelf(&self, x: &Target, t: &Turn) -> Result<Shelf, Stop> {
        let r = self.access(x, Mode::Read, t)?;
        if r.node.is_none() && self.unplaced(x, &self.locate(x)) {
            return Err(Self::open(x));
        }
        if let Some(s) = r.node.as_ref().and_then(|n| self.shape(n)) {
            return Ok(s);
        }
        // A holder of `publishHolderOf:` made from an object of a graph that no result names:
        // what it holds is that object's contents, which are open.
        if let Some(n) = &r.node
            && let Err(Some(o)) = self.held_from(n)
        {
            return Err(Self::open(&Target::Oid(o)));
        }
        Err(Stop::Unsupported(format!(
            "{x} is read as a shelf, which no publication of shop-2 made it"
        )))
    }

    /// `sumOfLabelsIn: x`: the sum of the labels of the entries in `x`'s contents, a list of
    /// shelves labelled by Integers.
    fn sum_of_labels(&self, x: &Target, t: &Turn) -> Result<i128, Stop> {
        let s = self.shelf(x, t)?;
        let Contents::List(members) = s.contents else {
            return Err(Stop::Unsupported(format!(
                "sumOfLabelsIn: {x}, whose contents are no list"
            )));
        };
        let mut sum = 0i128;
        for m in members {
            let Member::Obj(entry) = m else {
                return Err(Stop::Unsupported(format!(
                    "sumOfLabelsIn: {x}, whose contents hold a byte string"
                )));
            };
            match self.shelf(&entry, t)?.label {
                Value::Int(n) => sum += n,
                other => {
                    return Err(Stop::Unsupported(format!(
                        "sumOfLabelsIn: {x}, an entry of which is labelled {other}"
                    )));
                }
            }
        }
        Ok(sum)
    }

    /// The first entry of `x`'s contents, a list whose first entry is a shelf.
    fn first_of(&self, x: &Target, t: &Turn) -> Result<Target, Stop> {
        match self.shelf(x, t)?.contents {
            Contents::List(members) => match members.into_iter().next() {
                Some(Member::Obj(first)) => Ok(first),
                _ => Err(Stop::Unsupported(format!(
                    "the first entry of {x}'s contents, which is no shelf"
                ))),
            },
            _ => Err(Stop::Unsupported(format!(
                "the first entry of {x}'s contents, which are no list"
            ))),
        }
    }

    fn target(&self, v: &Value) -> Result<Target, Stop> {
        match v {
            Value::Ref { oid, timeline } if *timeline == self.h.header.timeline => {
                Ok(Target::Oid(*oid))
            }
            other => Err(Stop::Unsupported(format!(
                "{other} where shop-2 takes a live reference of the home's timeline"
            ))),
        }
    }

    fn kept_target(kept: &Kept) -> Result<Target, Stop> {
        match kept {
            Kept::Obj(t) | Kept::Relabelled(t) => Ok(t.clone()),
            Kept::Unknown => Err(Stop::Open(
                "what is kept, an object of a graph that keepFirstOf: reached and no result has \
                 named (the format's shop-2, 'Shelves')"
                    .into(),
            )),
            other => Err(Stop::Unsupported(format!(
                "a read of what is kept, where kept holds {other:?}"
            ))),
        }
    }

    /// `publishShelfHolding: x` and `publishLink: label holding: x`: a shelf holding `x`, frozen
    /// and published (§1.1.3 'The frozen graph must be closed over immutable objects'). A
    /// referent must be published deeply immutable, one of another home its flag taken from
    /// what the request declared: `ImmutabilityViolation` (4) where it was staged mutable,
    /// `UndeclaredRead` (9), `NotYetPublished` or `ObjectGone` (10, 11) as the flag test gives
    /// them. As a query it stops with `MutationRequiresRequest`; whether before or after the flag
    /// of a referent of another home, the format does not say, and that is refused as
    /// unsupported.
    fn hold(&self, selector: &str, x: &Value, t: &Turn) -> Result<Done, Stop> {
        if t.query {
            return match x {
                Value::Ref { oid, .. } if home_of(oid) != self.h.header.home => Err(
                    Stop::Unsupported(format!("{selector} of {oid}, of another home, as a query")),
                ),
                _ => Err(Stop::MutationRequiresRequest),
            };
        }
        if let Value::Ref { .. } = x {
            let x = self.target(x)?;
            if !self.access(&x, Mode::Test, t)?.flag {
                return Err(self.naming(4, &x));
            }
        }
        Ok(Done::Graph { keep_root: false })
    }

    /// `publishHolderOf: x` (the format, slice 5e5c): reads `x`'s contents, a list of shelves, as
    /// the reads do (of another home: 3, 9, 10, 11), then publishes a holder of the same entries,
    /// each a reference leaving the frozen graph whose flag is taken as `publishShelfHolding:`
    /// takes its referent's (§1.1.3: 4 where staged mutable). As a query, the read's failure is
    /// the query's (the format orders the read first), and the publication stops with
    /// `MutationRequiresRequest` where every entry's flag would let it commit; where one would not,
    /// which comes first the format does not say, and that is refused as unsupported.
    fn holder_of(&self, x: &Target, t: &Turn) -> Result<Done, Stop> {
        let Contents::List(members) = self.shelf(x, t)?.contents else {
            return Err(Stop::Unsupported(format!(
                "publishHolderOf: {x}, whose contents are no list"
            )));
        };
        for m in &members {
            let Member::Obj(entry) = m else {
                return Err(Stop::Unsupported(format!(
                    "publishHolderOf: {x}, whose contents hold a byte string"
                )));
            };
            match self.access(entry, Mode::Test, t) {
                Ok(r) if r.flag => {}
                _ if t.query => {
                    return Err(Stop::Unsupported(format!(
                        "publishHolderOf: {x} as a query, where the flag of its entry {entry} \
                         would refuse the publication"
                    )));
                }
                Ok(_) => return Err(self.naming(4, entry)),
                Err(stop) => return Err(stop),
            }
        }
        if t.query {
            return Err(Stop::MutationRequiresRequest);
        }
        Ok(Done::Graph { keep_root: false })
    }

    /// `republish: x` (version 6): `publishDeeplyImmutable` sent to `x`, which answers what the
    /// primitive answers (§1.1.3 'No in-place conversion', L323 to L324; L341; §1.1.4 L364). It
    /// needs `x`'s flag and reads none of its state, so it is decided as the flag test is
    /// ([`Mode::Test`]; §1.2 rule 2: a turn tests the object it sends `publishDeeplyImmutable`
    /// to): `x` deeply immutable, of the home or staged so under either kind of declaration, is
    /// answered unchanged and the turn commits, publishing nothing; `x` published mutable, of the
    /// home or of another home declared for reading or for testing, `ImmutabilityViolation` (4)
    /// naming `x` in every home (L324: not `CrossHomeTransaction`); of another home declared for
    /// neither, `UndeclaredRead` (9); nothing published under `x`'s OID, `NotYetPublished` or
    /// `ObjectGone` (10, 11) as the flag test gives them (§7.2 L2235). The format defines it as a
    /// request alone: as a query (§1.1.3 'Context': the publishing primitives stop with
    /// `MutationRequiresRequest` outside a turn, while §1.1.4 has a query that tests a flag fail
    /// as a turn would be rejected) it is refused as unsupported.
    fn republish(&self, x: &Value, t: &Turn) -> Result<Done, Stop> {
        if t.query {
            return Err(Stop::Unsupported(
                "republish: as a query, which the format defines as a request alone".into(),
            ));
        }
        let x = self.target(x)?;
        if self.access(&x, Mode::Test, t)?.flag {
            Ok(Done::Names(x))
        } else {
            Err(self.naming(4, &x))
        }
    }

    /// `relabel: x` (and `relabelKept`, as it does to the kept shelf): reads `x`'s contents and
    /// stores `"relabelled"` into its label, both sends to `x` (§1.1.4; the format): the read
    /// decides an object of another home (3, 9, 10, 11), the store a deeply immutable one (4, or a
    /// query's `mutationRequiresRequest`). A mutable shelf of the home's own takes the label; the
    /// result is left open.
    fn relabel(&self, x: &Target, kept: &Kept, t: &Turn) -> Result<Done, Stop> {
        self.shelf(x, t)?;
        self.access(x, Mode::Store, t)?;
        if t.query {
            return Err(Stop::MutationRequiresRequest);
        }
        let after = match kept {
            Kept::Obj(k) | Kept::Relabelled(k) if self.norm(k) == self.norm(x) => {
                Kept::Relabelled(x.clone())
            }
            other => other.clone(),
        };
        Ok(Done::Stored(after))
    }

    /// `shop-2`'s operations beside `shop-1`'s (the format, 'The operation specification
    /// `shop-2`'), for a request or (`t.query`) a query, which stops with
    /// `MutationRequiresRequest` where it would store, publish or enqueue (§1.1.4, R5.6).
    fn shop2(
        &self,
        selector: &str,
        args: &[Value],
        items: &BTreeMap<String, i128>,
        kept: &Kept,
        t: &Turn,
    ) -> Result<Done, Stop> {
        let stores = |done: Done| {
            if t.query {
                Err(Stop::MutationRequiresRequest)
            } else {
                Ok(done)
            }
        };
        let count = |v: &Value| matches!(v, Value::Int(n) if *n >= 0);
        let v12 = self.h.header.version >= 12;
        match (selector, args) {
            ("publishCatalogue:of:", [c, s]) if count(c) && count(s) => {
                stores(Done::Graph { keep_root: false })
            }
            ("publishChainOf:", [Value::Int(n)]) if *n >= 1 => {
                stores(Done::Graph { keep_root: false })
            }
            ("publishBlob:", [s]) if count(s) => stores(Done::Graph { keep_root: false }),
            ("publishShelfHolding:", [x]) => self.hold(selector, x, t),
            // The format: publishLink: label holding: x "publishes a shelf labelled label, an
            // Integer, whose contents are x, nil or a reference argument, as
            // publishShelfHolding: publishes its holder, with the same outcomes".
            ("publishLink:holding:", [Value::Int(_), x @ (Value::Nil | Value::Ref { .. })]) => {
                self.hold(selector, x, t)
            }
            ("publishLeaves:", [Value::Int(n)]) if *n >= 1 => {
                stores(Done::Graph { keep_root: false })
            }
            ("publishHolderOf:", [x]) => self.holder_of(&self.target(x)?, t),
            ("publishMarkedShelf", []) => stores(Done::Graph { keep_root: true }),
            ("labelOf:", [x]) => Ok(Done::Value(self.shelf(&self.target(x)?, t)?.label)),
            ("sumOfLabelsIn:", [x]) => Ok(Done::Value(Value::Int(
                self.sum_of_labels(&self.target(x)?, t)?,
            ))),
            ("firstOf:", [x]) => Ok(Done::Names(self.first_of(&self.target(x)?, t)?)),
            ("sumAlong:", [x]) => {
                let mut at = self.target(x)?;
                let mut sum = 0i128;
                for _ in 0..CLOSURE_LIMIT {
                    let s = self.shelf(&at, t)?;
                    let Value::Int(n) = s.label else {
                        return Err(Stop::Unsupported(format!(
                            "sumAlong: through {at}, labelled {}",
                            s.label
                        )));
                    };
                    sum += n;
                    match s.contents {
                        Contents::Nil => return Ok(Done::Value(Value::Int(sum))),
                        Contents::Obj(next) => at = next,
                        _ => {
                            return Err(Stop::Unsupported(format!(
                                "sumAlong: through {at}, whose contents are no shelf and not nil"
                            )));
                        }
                    }
                }
                Err(Stop::Unsupported(
                    "sumAlong: along a chain without end".into(),
                ))
            }
            ("relabel:", [x]) => self.relabel(&self.target(x)?, kept, t),
            ("isImmutable:", [x]) => Ok(Done::Value(bool_of(
                self.access(&self.target(x)?, Mode::Test, t)?.flag,
            ))),
            // Version 6 adds it to shop-2 (the format's 'What version 6 changes').
            ("republish:", [x]) if self.h.header.version >= 6 => self.republish(x, t),
            ("countAt:of:", [shop, Value::Str(_)]) => {
                let shop = self.target(shop)?;
                self.access(&shop, Mode::Read, t)?;
                Err(Stop::Unsupported(format!(
                    "countAt: {shop}, which shop-2 defines for another home's root alone"
                )))
            }
            ("testIfMarked:", [x]) => match kept {
                Kept::Nil => Ok(Done::Value(Value::Sym("notMarked".into()))),
                _ => Ok(Done::Value(bool_of(
                    self.access(&self.target(x)?, Mode::Test, t)?.flag,
                ))),
            },
            ("keep:", [x]) => {
                let k = match x {
                    Value::Ref { .. } => Kept::Obj(self.target(x)?),
                    v => Kept::Value(v.clone()),
                };
                stores(Done::Kept(Value::True, k))
            }
            ("keepFirstOf:", [x]) => {
                let first = self.first_of(&self.target(x)?, t)?;
                stores(Done::Kept(Value::True, Kept::Obj(first)))
            }
            ("keepNewShelf", []) => stores(Done::NewKept),
            ("labelOfKept", []) => match kept {
                Kept::Relabelled(x) => {
                    self.access(x, Mode::Read, t)?;
                    Ok(Done::Value(Value::Str("relabelled".into())))
                }
                _ => Ok(Done::Value(self.shelf(&Self::kept_target(kept)?, t)?.label)),
            },
            ("keptLabelsAnd:", [Value::Str(label)]) => {
                let sum = self.sum_of_labels(&Self::kept_target(kept)?, t)?;
                let n = items.get(label).ok_or(Stop::AnyFailure)?;
                Ok(Done::Value(Value::Array(vec![
                    Value::Int(sum),
                    Value::Int(*n),
                ])))
            }
            ("sumOfKept", []) => {
                let holder = Self::kept_target(kept)?;
                match self.shelf(&holder, t)?.contents {
                    Contents::Obj(c) => Ok(Done::Value(Value::Int(self.sum_of_labels(&c, t)?))),
                    _ => Err(Stop::Unsupported(format!(
                        "sumOfKept, where the kept {holder} holds no object"
                    ))),
                }
            }
            ("isKeptImmutable", []) => Ok(Done::Value(bool_of(
                self.access(&Self::kept_target(kept)?, Mode::Test, t)?.flag,
            ))),
            // The format: "a turn is rejected with reason 3 naming it where it was declared, for
            // reading or for testing alone, and with reason 9 where it was not, and a query fails
            // with reason 3 wherever it was declared".
            ("countOfKept:", [Value::Str(_)]) => {
                let shop = Self::kept_target(kept)?;
                self.access(&shop, Mode::Read, t)?;
                Err(Stop::Unsupported(format!(
                    "countOfKept: of {shop}, which shop-2 defines for another home's root alone"
                )))
            }
            // The format: relabelKept stores into the kept shelf's label, "as a request, as
            // relabel: does to it; as a query, it stops with mutationRequiresRequest (R5.6),
            // whether kept is of another home or the shop's own".
            ("relabelKept", []) => {
                let x = Self::kept_target(kept)?;
                if t.query {
                    return Err(Stop::MutationRequiresRequest);
                }
                self.relabel(&x, kept, t)
            }
            // Version 12's requests (the format, 'The operation specification `shop-2`'). As a
            // query `countOf:` is `shop-1`'s, and the other two stop where they would enqueue or
            // publish (§2.3 L368); `enqueueMany: 0` enqueues nothing.
            (COUNT_OF, [Value::Str(label)]) if v12 && !t.query => match items.get(label) {
                Some(n) => Ok(Done::Value(Value::Int(*n))),
                None => Err(Stop::AnyFailure),
            },
            (ENQUEUE_MANY, [Value::Int(0)]) if v12 => Ok(Done::Value(Value::Int(0))),
            (ENQUEUE_MANY, [Value::Int(n)]) if v12 && (1..=MOST_EFFECTS).contains(n) => {
                stores(Done::Enqueued(*n))
            }
            (KEEP_ITEMS, [Value::Int(c)])
                if v12 && usize::try_from(*c).is_ok_and(|c| c < usize::MAX) =>
            {
                stores(Done::KeptItems(*c))
            }
            _ => Ok(Done::ShopOne),
        }
    }

    /// `shop-2` for a keyed request whose receiver is the home's root.
    pub(super) fn shop2_request(
        &self,
        b: &Binding,
        items: &BTreeMap<String, i128>,
        kept: &Kept,
        t: &Turn,
    ) -> RequestOutcome {
        let same = || State::Shop2 {
            items: items.clone(),
            kept: kept.clone(),
        };
        let committed = |result: Value| Outcome::Committed {
            result,
            effects: Vec::new(),
        };
        match self.shop2(&b.selector, &b.args, items, kept, t) {
            Ok(Done::Value(v)) => RequestOutcome::Outcome(committed(v), same()),
            Ok(Done::Names(x)) => match (self.oid_of(&x), x) {
                (Some(oid), _) => RequestOutcome::Outcome(
                    committed(Value::Ref {
                        oid,
                        timeline: self.h.header.timeline,
                    }),
                    same(),
                ),
                (None, Target::Node(n)) => RequestOutcome::NamesNode(n, same()),
                (None, Target::Oid(_)) => unreachable!("an OID names itself"),
            },
            Ok(Done::Kept(v, k)) => RequestOutcome::Outcome(
                committed(v),
                State::Shop2 {
                    items: items.clone(),
                    kept: k,
                },
            ),
            Ok(Done::Graph { keep_root }) => RequestOutcome::Graph { keep_root },
            Ok(Done::NewKept) => RequestOutcome::NewKept,
            Ok(Done::Stored(k)) => RequestOutcome::CommittedAnyResult(State::Shop2 {
                items: items.clone(),
                kept: k,
            }),
            Ok(Done::Enqueued(n)) => RequestOutcome::Outcome(
                Outcome::Committed {
                    result: Value::Int(n),
                    effects: (1..=n).map(Value::Int).collect(),
                },
                same(),
            ),
            Ok(Done::KeptItems(c)) => RequestOutcome::Publishes {
                objects: c as usize + 1,
                result: Some(Value::Int(c)),
            },
            Ok(Done::ShopOne) => {
                match Self::shop_request(b, items, self.h.header.version) {
                    RequestOutcome::Outcome(o, State::Shop(i)) => RequestOutcome::Outcome(
                        o,
                        State::Shop2 {
                            items: i,
                            kept: kept.clone(),
                        },
                    ),
                    RequestOutcome::Unsupported(_) => RequestOutcome::Unsupported(
                        super::unsupported("shop-2", "request", &b.selector, &b.args),
                    ),
                    other => other,
                }
            }
            Err(Stop::Reject(reason, detail)) => {
                RequestOutcome::Outcome(Outcome::Rejected { reason, detail }, same())
            }
            Err(Stop::RejectNode(reason, n)) => RequestOutcome::RejectedNamingNode(reason, n),
            Err(Stop::Unpublished(o)) => RequestOutcome::Unpublished(o),
            Err(Stop::MustBeUnpublished(why)) => RequestOutcome::MustBeUnpublished(why),
            Err(Stop::AnyFailure) => RequestOutcome::RejectedAnyDetail(1),
            Err(Stop::MutationRequiresRequest) => RequestOutcome::Unsupported(
                "MutationRequiresRequest in a turn, which shop-2 does not give".into(),
            ),
            Err(Stop::Unsupported(why)) => RequestOutcome::Unsupported(why),
            Err(Stop::Open(why)) => RequestOutcome::Open(why),
        }
    }

    /// `shop-2` for a strict query (or a stale read) whose receiver is the home's root.
    pub(super) fn shop2_query(
        &self,
        q: &Query,
        items: &BTreeMap<String, i128>,
        kept: &Kept,
        t: &Turn,
    ) -> QueryOutcome {
        match self.shop2(&q.selector, &q.args, items, kept, t) {
            Ok(Done::Value(v)) => QueryOutcome::Read(v),
            Ok(Done::Names(x)) => match (self.oid_of(&x), x) {
                (Some(oid), _) => QueryOutcome::Read(Value::Ref {
                    oid,
                    timeline: self.h.header.timeline,
                }),
                (None, Target::Node(n)) => QueryOutcome::ReadsNode(n),
                (None, Target::Oid(_)) => unreachable!("an OID names itself"),
            },
            Ok(
                Done::Kept(..)
                | Done::Graph { .. }
                | Done::NewKept
                | Done::Stored(_)
                | Done::Enqueued(_)
                | Done::KeptItems(_),
            ) => QueryOutcome::MutationRequiresRequest,
            Ok(Done::ShopOne) => match Self::shop_query(q, items, self.h.header.version) {
                QueryOutcome::Unsupported(_) => QueryOutcome::Unsupported(super::unsupported(
                    "shop-2",
                    "query",
                    &q.selector,
                    &q.args,
                )),
                other => other,
            },
            Err(Stop::Reject(reason, detail)) => QueryOutcome::Fails { reason, detail },
            Err(Stop::RejectNode(reason, n)) => QueryOutcome::FailsNamingNode(reason, n),
            Err(Stop::Unpublished(o)) => QueryOutcome::Unpublished(o),
            Err(Stop::MustBeUnpublished(why)) => QueryOutcome::MustBeUnpublished(why),
            Err(Stop::AnyFailure) => QueryOutcome::FailsAnyDetail,
            Err(Stop::MutationRequiresRequest) => QueryOutcome::MutationRequiresRequest,
            Err(Stop::Unsupported(why)) => QueryOutcome::Unsupported(why),
            Err(Stop::Open(why)) => QueryOutcome::Open(why),
        }
    }

    /// The query `isDeeplyImmutable` sent to a published object of the home other than its root:
    /// its flag (§1.1.3, 'The flag test reads no state').
    pub(super) fn flag_query(&self, receiver: &Oid) -> QueryOutcome {
        match self
            .facts
            .and_then(|w| w.flags.get(receiver).copied().flatten())
        {
            Some(flag) => QueryOutcome::Read(bool_of(flag)),
            None => QueryOutcome::Unsupported(format!(
                "isDeeplyImmutable sent to {receiver}, published by an operation whose objects' \
                 flag the oracle does not know"
            )),
        }
    }

    /// Why `v` does not name the object `n` of a graph, if it does not: a live reference in the
    /// home's timeline to an OID that the transition that published `n` published, and that names
    /// no other object; `n`'s OID if one is known. The format leaves open which OID each object
    /// of a graph takes, and an object has one (§1.1.1).
    pub(super) fn names_node(&self, n: &NodeKey, v: &Value) -> Result<Oid, String> {
        let timeline = self.h.header.timeline;
        let Value::Ref { oid, timeline: t } = v else {
            return Err(format!("{v} is no live reference, where {n} is answered"));
        };
        if *t != timeline {
            return Err(format!(
                "a live reference of timeline {t}, not the home's {timeline}"
            ));
        }
        let published = self
            .facts
            .and_then(|w| w.pubs.get(&(n.home, n.revision)))
            .is_some_and(|p| p.published.contains(oid));
        if !published {
            return Err(format!(
                "OID {oid}, which the transition that published {n} did not publish"
            ));
        }
        if let Some(b) = self.bound_oid(n)
            && b != *oid
        {
            return Err(format!(
                "OID {oid} names {n}, which a result named as OID {b}"
            ));
        }
        if let Some(m) = self.node_of(oid)
            && m != *n
        {
            return Err(format!("OID {oid} names {n}, where it is {m}"));
        }
        Ok(*oid)
    }

    /// Binds `n` to the OID that `v` names, as `what` answers it, or reports why it cannot.
    pub(super) fn bind(&mut self, seq: u64, n: &NodeKey, v: &Value, what: &str) -> bool {
        match self.names_node(n, v) {
            Ok(oid) => {
                if self.bound_oid(n).is_none() {
                    self.learned.push((n.clone(), oid, seq));
                }
                true
            }
            Err(why) => {
                let msg = format!(
                    "{what}: {why} (shop-2 leaves open which OID each object of a graph takes, \
                     and an object has one OID, §1.1.1)"
                );
                self.reject(Check::Outcome, Some(seq), msg);
                false
            }
        }
    }
}

impl Oracle<'_> {
    /// A completion of a publication of a graph of shelves (`Graph`): it commits with no
    /// instruction, publishes at least the graph's root, and answers a live reference to the root
    /// in the home's timeline, under an OID among those it publishes, which no earlier transition
    /// published and which lies inside the home's reservations when it commits (§1.1.1; the
    /// format's `shop-2`, 'Shelves'). How many objects it publishes beside the root the format
    /// leaves open. `publishMarkedShelf` keeps the root.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn graph_completion(
        &mut self,
        s: Option<u64>,
        r: u64,
        key: &Key,
        binding: &Binding,
        recorded: &Outcome,
        published: &[Oid],
        keep_root: bool,
        state: &State,
    ) -> (Outcome, State) {
        let hd = &self.h.header;
        let (timeline, version) = (hd.timeline, hd.version);
        let op = binding.selector.clone();
        let mut findings: Vec<String> = Vec::new();
        if published.is_empty() {
            findings.push(format!(
                "key {key} at revision {r} publishes nothing; shop-2's {op} publishes a graph, \
                 its root at least"
            ));
        }
        let mut root = None;
        match recorded {
            Outcome::Rejected { .. } => findings.push(format!(
                "the log records {} for key {key} at revision {r}; shop-2's {op} commits here",
                describe(recorded)
            )),
            Outcome::Committed {
                result: Value::Ref { oid, timeline: t },
                ..
            } => {
                root = Some(*oid);
                if *t != timeline {
                    findings.push(format!(
                        "the result of key {key} is a live reference of timeline {t}, not the \
                         home's timeline {timeline} (§1.1.1)"
                    ));
                }
                if !published.contains(oid) {
                    findings.push(format!(
                        "the result of key {key} names OID {oid}, which its transition does not \
                         publish: shop-2's {op} answers a reference to the root it publishes"
                    ));
                }
                if let Some(first) = self.published.get(oid) {
                    findings.push(format!(
                        "the result of key {key} names OID {oid}, published by the transition of \
                         revision {first}: shop-2's {op} publishes under fresh OIDs (§1.1.1)"
                    ));
                }
                let serial = oid.serial();
                if version >= 2 && !covered(&self.oid_ranges, serial, serial) {
                    findings.push(format!(
                        "the result of key {key} names OID {oid} (serial {serial}), outside the \
                         home's reservations of OIDs held when its transition commits, {:?} \
                         (§1.1.1)",
                        self.oid_ranges
                    ));
                }
            }
            Outcome::Committed { result, .. } => findings.push(format!(
                "the log records the result {result} for key {key} at revision {r}; shop-2's {op} \
                 answers a live reference to the root it publishes"
            )),
        }
        let ok = findings.is_empty();
        for msg in findings {
            self.reject(Check::Outcome, s, msg);
        }
        let truth = match recorded {
            Outcome::Committed { result, .. } => result.clone(),
            Outcome::Rejected { .. } => Value::Nil,
        };
        let after = match (state, root) {
            (State::Shop2 { items, .. }, Some(oid)) if keep_root && ok => State::Shop2 {
                items: items.clone(),
                kept: Kept::Obj(Target::Oid(oid)),
            },
            _ => state.clone(),
        };
        (
            Outcome::Committed {
                result: truth,
                effects: Vec::new(),
            },
            after,
        )
    }

    /// A completion whose outcome rests on what the format leaves open (`Open`): the recorded
    /// outcome is taken, with a note; what `keepFirstOf:` keeps is then unknown.
    pub(super) fn open_completion(
        &mut self,
        s: Option<u64>,
        binding: &Binding,
        recorded: &Outcome,
        state: &State,
        why: String,
    ) -> (Outcome, State) {
        let msg = format!("the recorded outcome taken: it rests on {why}");
        self.note(Check::Outcome, s, msg);
        let after = match (state, recorded) {
            (State::Shop2 { items, .. }, Outcome::Committed { .. })
                if binding.selector == "keepFirstOf:" =>
            {
                State::Shop2 {
                    items: items.clone(),
                    kept: Kept::Unknown,
                }
            }
            _ => state.clone(),
        };
        (recorded.clone(), after)
    }

    /// `keepNewShelf`: commits with the result `true` and no instruction, and keeps a new shelf
    /// of the home's own, mutable, labelled `"kept"`. The format says the shelf is never
    /// published, where §1.1.1 has a turn publish what it first installs: what the completion
    /// publishes is not checked.
    pub(super) fn new_kept(
        &mut self,
        s: Option<u64>,
        r: u64,
        key: &Key,
        recorded: &Outcome,
        state: &State,
    ) -> (Outcome, State) {
        let expected = Outcome::Committed {
            result: Value::True,
            effects: Vec::new(),
        };
        if *recorded != expected {
            let msg = format!(
                "the log records {} for key {key} at revision {r}; shop-2's keepNewShelf gives {}",
                describe(recorded),
                describe(&expected)
            );
            self.reject(Check::Outcome, s, msg);
        }
        let after = match state {
            State::Shop2 { items, .. } => State::Shop2 {
                items: items.clone(),
                kept: Kept::Obj(Target::Node(NodeKey {
                    home: self.h.header.home,
                    revision: r,
                    path: Vec::new(),
                })),
            },
            other => other.clone(),
        };
        (expected, after)
    }
}

fn bool_of(b: bool) -> Value {
    if b { Value::True } else { Value::False }
}
