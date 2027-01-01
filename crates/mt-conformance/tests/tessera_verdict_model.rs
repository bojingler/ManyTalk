//! What the voters of a fenced lineage show of its log (TESSERA §6.4.4, "What a recovered log shows",
//! L1764 to L1773), as a pure function, and an executable model of a small Raft group under a fence on
//! `stateright`, which judges that function in every state after the fence (slice 9e1; TM9). Written
//! from the specification alone, never from the implementation. `L2710` is line 2710 of
//! `spec/TESSERA_foundation_specification.md`.
//!
//! # The function
//!
//! [`judge`] takes what reconciliation read of each voter of one group ([`Evidence`]) and says how far
//! the log is shown committed, and of each entry and each key whether it is shown committed, shown not
//! committed (a key: not admitted), or open. It knows nothing of the model. Both read and write the
//! form of `tests/fixtures/tessera/verdicts.txt`, whose head describes it: the cases there are for
//! every implementation of the same rules, and the port's own judges them in the image's tests
//! (`TesseraVerdictCasesTest`). Evidence that Raft allows no history to leave is refused whole.
//!
//! What it rests on: a commit position, or a base, of one voter (L1767); a majority that is shown to
//! hold an entry as eligible, accepted from the leader of the entry's own term (L1769; L1698); that two
//! logs which hold an entry of one index and term are the same through it (Raft's log matching). An
//! entry is not committed where those that hold it, in their logs or in their applied state, and those
//! that could not be read are fewer than a majority (L1770), or where an entry of another term is shown
//! committed at its index, or at that of an entry before it in a log that holds it (finding 45, which the
//! next text answers so). A copy's cut
//! shows that its index is committed, and not that its voter's own log is: a voter that took a
//! leader's checkpoints begins its log after the least of their cuts, and may keep a stale entry above
//! it.
//!
//! Of a key a voter's own copy says more (finding 52, which the next text answers so). Where an entry of
//! the key stands at or before the copy's cut, the voter's log does not show it, and the copy's table
//! lacks the key, the voter does not hold that entry in its applied state. Each copy speaks for its own
//! voter alone, and the count of L1770 decides with it. A voter that was rebuilt and is not whole yet
//! counts with those not read, whatever its copy lacks, and what shows a key completed goes first. The
//! sign of the entry itself stays what it is without this: the form does not say which home a copy, or
//! an entry without a key, belongs to.
//!
//! # What is modelled
//!
//! One group of three voters (five in random runs), in at most three terms with at most three entries,
//! each with a key or none. A leader proposes; a voter writes the next entry that a leader sent it, over
//! whatever it has at that index, with the term of that leader beside the entry; validates the fence for
//! all that is on its disk, and reports it; writes its record of eligibility, with the commit position
//! that it knows. These are steps of their own, so a voter can stop between any two of them. A leader
//! writes and validates its own entries as the others do (L1695), counts the reports of entries of its
//! own term, and answers their callers. A voter learns the commit position from its leader. An election
//! is a candidacy, votes, each written and then validated, and the candidate's log, which must not be
//! behind any voter's that votes for it. A voter makes a checkpoint of what it knows as committed, drops
//! its log up to it, and takes a leader's checkpoints where the leader has dropped more: those of a
//! group that hosts several homes, whose cuts differ. A restart loses what was in memory alone. A voter
//! may lose all that it has, before the fence or after it, and is never read again; or find its log
//! damaged, and rebuild it from its leader's, without a vote until it holds what the leader's log then
//! held (§2.1, L904). Its checkpoint may be damaged with it, of which the manifest is left: its cut then
//! says more than its table holds.
//!
//! The fence is one step, after which no voter validates anything. Everything else goes on: a stalled
//! write reaches its disk, a record is written, a voter restarts, a leader learns late of a quorum.
//!
//! Under mechanism 2 a stored write is a valid write, no voter keeps a record of eligibility, and the
//! fence stops every voter.
//!
//! # What is checked
//!
//! A ghost keeps, for each entry, which voters held it as eligible, accepted from the leader of its own
//! term. An entry that a majority held so is committed, and so is every entry before it in that log
//! (L1698). In every state after the fence, for every set of voters unread:
//!
//! - **(V1)** what is shown committed is committed: the highest index, every entry, every key;
//! - **(V2)** what is shown not committed is not, and no key is proved not admitted that was, one that
//!   the evidence does not name among them;
//! - **(V3)** no key whose caller was answered `Committed` is proved not admitted;
//! - **(V5)** no evidence that a history leaves is refused as contradictory; with a fault it may be;
//! - **(Q)** no leader takes an entry as committed, before the fence or after it, that no majority held
//!   as eligible before it (L1698, "To learn late of a quorum is not to form one");
//! - **(O)** the ghost has one committed entry at an index: L1698's rule is Raft's.
//!
//! And **(V4)**, how tight the verdicts are, which is printed and not required: for each distinct
//! evidence the model collects whether histories with both truths lead to it. Where all agree on an
//! entry that the function leaves open, the rule is weaker than it could be. [`Beyond`] names the
//! reasonings that would settle such entries, and the tests check each of them against every history.
//! Two hold only in a group where no voter was ever rebuilt: a rebuilt voter accepts again, from the
//! present leader, what it had accepted from an earlier one, and nothing in the evidence says that a
//! rebuild has ended. Of the keys it prints besides how many the voters' own copies show as not admitted
//! that were open before finding 52.
//!
//! # Short cuts
//!
//! The larger configurations take no step that adds neither evidence nor truth. After the fence only
//! steps remain that could have come before it, so the fence is the last step; a wiped voter shows what
//! a voter shows that is not read; a vote for another is validated as it is written (a candidate can be
//! elected without its own); elected candidates lead, leaders commit and their voters learn it at once,
//! and a voter that writes its record or makes its checkpoint chooses among all the positions that it
//! can have known, and between what it holds as eligible and what it would after a restart.
//! `the_short_cuts_lose_nothing` compares small configurations with and without them: the same
//! evidence, with the same truths. In both, voters 1 and 2 are exchanged where that makes one state of
//! two.
//!
//! # Assumptions, named (§7.8, L2815)
//!
//! The old lineage is fenced: after the fence nothing validates, whatever the mechanism, and no lease or
//! clock is modelled. A voter's storage keeps what it acknowledged, but for the two losses above, each
//! of which its voter, or the record of what was kept, knows of. Every message is attributed to its true
//! sender. The first election is over at the start, with every vote for voter 0: over empty logs it
//! decides nothing that a verdict could rest on. A term has at most one candidate, since a second can
//! only lose.
//!
//! # Not modelled
//!
//! Joint configurations (L2720) and every change of membership; the evidence of L1768 (a registration at
//! the journal); retirement, so a whole copy's table holds every key up to its cut; the homes of a
//! group, so a copy is one for all of them; the vote in the record of eligibility, which no verdict
//! reads; admission, so a leader may propose before it is ready, and proposes no key that its own log
//! holds; more than one candidate in a term; progress.
//!
//! # Deliberate faults
//!
//! Each [`Fault`] is a switch, in the group or in the reconciliation. `every_fault_is_found` finds those
//! of §7.8 (L2992 to L2997) and of §7.6 (L2736, L2740) that concern what a log shows, each with a
//! shortest run; `what_the_verdicts_rest_on` finds six that the specification does not list. Apart from
//! them, [`one_copy_is_enough`] is the rule that finding 52 turns down. No history of this model breaks
//! it, for it is right by logic; [`Altered`] shows what one altered copy does to it, and to the count.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use stateright::{Checker, Model, Property};

// ----- the evidence and its written form ---------------------------------------------------------

/// Keys as a set of letters: bit 0 is `a`.
type Keys = u32;

/// An entry in a voter's log: its term, the term of the leader from which the voter accepted it
/// (L1696), and its key's bit, 0 for none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Held {
    term: u8,
    accepted: u8,
    key: Keys,
}

/// The retained state of a voter that was read after the fence.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Readable {
    /// Rebuilt from its peers, and not yet holding again all that it once acknowledged (§2.1,
    /// L904).
    rebuilt: bool,
    /// The log begins after this index, whose entry had this term.
    base: u8,
    base_term: u8,
    log: Vec<Held>,
    /// The record of eligibility, an index and its entry's term (L1696).
    eligible: Option<(u8, u8)>,
    /// The recorded commit position, 0 for none.
    commit: u8,
    /// The checkpoint's cut, and the keys whose completions its table holds.
    copy: Option<(u8, Keys)>,
}

impl Readable {
    fn last(&self) -> u8 {
        self.base + self.log.len() as u8
    }

    fn get(&self, index: u8) -> Option<&Held> {
        let k = index.checked_sub(self.base + 1)?;
        self.log.get(usize::from(k))
    }

    /// The term of the entry at `index`, the base's own among them.
    fn term_at(&self, index: u8) -> Option<u8> {
        if index == self.base {
            return Some(self.base_term);
        }
        self.get(index).map(|h| h.term)
    }

    /// How far the record of eligibility covers the log. A record whose term is not that of the
    /// entry at its index covers nothing.
    fn eligible_through(&self) -> u8 {
        match self.eligible {
            Some((i, t)) if self.term_at(i) == Some(t) => i,
            _ => 0,
        }
    }

    /// How far the voter's applied state reaches: its base or its copy's cut.
    fn applied(&self) -> u8 {
        self.base.max(self.copy.map_or(0, |(cut, _)| cut))
    }
}

/// What reconciliation reads of one group: `None` for a voter that could not be read, for whatever
/// reason (§6.4.3, "A record of what was kept", "What destruction forecloses").
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Evidence {
    /// Mechanisms 1 and 3: a write counts only where it is shown eligible. Under mechanism 2 every
    /// stored write is a valid write (L1769).
    needs_eligibility: bool,
    voters: Vec<Option<Readable>>,
}

impl Evidence {
    /// The letters that the evidence names, in its logs and in its copies' tables.
    fn named(&self) -> Keys {
        self.voters.iter().flatten().fold(0, |keys, v| {
            v.log
                .iter()
                .fold(keys | v.copy.map_or(0, |(_, k)| k), |k, h| k | h.key)
        })
    }

    /// Whether a log that was read holds the entry (index, term) with this key.
    fn carries(&self, i: u8, t: u8, key: Keys) -> bool {
        let of = |v: &Readable| v.get(i).is_some_and(|h| h.term == t && h.key == key);
        self.voters.iter().flatten().any(of)
    }

    /// The voters that cannot show that they lack an entry: those not read and those rebuilt.
    fn silent(&self) -> usize {
        self.voters
            .iter()
            .filter(|v| v.as_ref().is_none_or(|v| v.rebuilt))
            .count()
    }

    fn majority(&self) -> usize {
        self.voters.len() / 2 + 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Sign {
    Committed,
    NotCommitted,
    Open,
}

impl Sign {
    fn char(self) -> char {
        match self {
            Sign::Committed => '+',
            Sign::NotCommitted => '-',
            Sign::Open => '?',
        }
    }
}

/// What the evidence shows.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Verdicts {
    /// The evidence contradicts itself: nothing else here may be used.
    refused: bool,
    /// The highest index shown committed, 0 for none.
    committed: u8,
    /// Every distinct entry (index, term) that a readable voter's log holds, in ascending order.
    entries: Vec<(u8, u8, Sign)>,
    /// Every letter that the evidence names, in alphabetical order.
    keys: Vec<(Keys, Sign)>,
    /// The letters that only the voters' own copies show as not admitted (finding 52): the signs of
    /// their entries alone leave them open.
    by_copies: Keys,
    /// A key that nothing read names: not admitted, or open where the voters that could not be
    /// read leave room for its entry (L1772).
    unnamed: Sign,
}

impl Verdicts {
    fn of(&self, key: Keys) -> Sign {
        let named = self.keys.iter().find(|x| x.0 == key);
        named.map_or(self.unnamed, |x| x.1)
    }
}

fn letters(keys: Keys) -> String {
    (0..26u8)
        .filter(|k| keys & (1 << k) != 0)
        .map(|k| char::from(b'a' + k))
        .collect()
}

fn write_voter(v: Option<&Readable>) -> String {
    let Some(v) = v else {
        return "-".to_string();
    };
    let log: Vec<String> = v
        .log
        .iter()
        .map(|h| {
            let key = if h.key == 0 {
                "_".to_string()
            } else {
                letters(h.key)
            };
            format!("{}/{}{key}", h.term, h.accepted)
        })
        .collect();
    let eligible = v
        .eligible
        .map_or("-".to_string(), |(i, t)| format!("{i}.{t}"));
    let copy = v
        .copy
        .map_or("-".to_string(), |(cut, k)| format!("{cut}{}", letters(k)));
    format!(
        "{}{}.{}:{}:{eligible}:{}:{copy}",
        if v.rebuilt { "r" } else { "" },
        v.base,
        v.base_term,
        log.join(","),
        v.commit
    )
}

fn write_evidence(e: &Evidence) -> String {
    let mut out = if e.needs_eligibility { "m3" } else { "m2" }.to_string();
    for v in &e.voters {
        out.push(' ');
        out.push_str(&write_voter(v.as_ref()));
    }
    out
}

fn write_verdicts(v: &Verdicts) -> String {
    if v.refused {
        return "refused".to_string();
    }
    let mut out = format!("c{}", v.committed);
    for (i, t, sign) in &v.entries {
        write!(out, " {i}.{t}{}", sign.char()).expect("a string");
    }
    out.push_str(" |");
    for (k, sign) in &v.keys {
        write!(out, " {}{}", letters(*k), sign.char()).expect("a string");
    }
    out
}

fn write_case(e: &Evidence) -> String {
    format!("{} => {}", write_evidence(e), write_verdicts(&judge(e)))
}

fn read_number(text: &str) -> Result<u8, String> {
    text.parse().map_err(|_| format!("no number: {text:?}"))
}

fn read_pair(text: &str, by: char) -> Result<(u8, u8), String> {
    let (a, b) = text
        .split_once(by)
        .ok_or_else(|| format!("no {by:?} in {text:?}"))?;
    Ok((read_number(a)?, read_number(b)?))
}

fn read_keys(text: &str) -> Result<Keys, String> {
    text.chars().try_fold(0, |keys, c| match c {
        'a'..='z' => Ok(keys | 1 << (c as u8 - b'a')),
        _ => Err(format!("no key letter: {c:?}")),
    })
}

fn read_voter(text: &str) -> Result<Option<Readable>, String> {
    if text == "-" {
        return Ok(None);
    }
    let (rebuilt, rest) = match text.strip_prefix('r') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let fields: Vec<&str> = rest.split(':').collect();
    let [base, entries, eligible, commit, copy] = fields[..] else {
        return Err(format!("not five fields: {text:?}"));
    };
    let (base, base_term) = read_pair(base, '.')?;
    let mut log = Vec::new();
    for entry in entries.split(',').filter(|e| !e.is_empty()) {
        let (terms, key) = entry.split_at(entry.len() - 1);
        let (term, accepted) = read_pair(terms, '/')?;
        let key = if key == "_" { 0 } else { read_keys(key)? };
        log.push(Held {
            term,
            accepted,
            key,
        });
    }
    let eligible = match eligible {
        "-" => None,
        pair => Some(read_pair(pair, '.')?),
    };
    let copy = match copy {
        "-" => None,
        copy => {
            let digits = copy
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(copy.len());
            Some((read_number(&copy[..digits])?, read_keys(&copy[digits..])?))
        }
    };
    let v = Readable {
        rebuilt,
        base,
        base_term,
        log,
        eligible,
        commit: read_number(commit)?,
        copy,
    };
    if v.commit > v.last() {
        return Err(format!("a commit position past the last index: {text:?}"));
    }
    if v.base > 0 && v.copy.is_none_or(|(cut, _)| cut < v.base) {
        return Err(format!("a base without a copy at or after it: {text:?}"));
    }
    let mut below = v.base_term;
    for h in &v.log {
        if h.term < below || h.accepted < h.term {
            return Err(format!("terms that fall: {text:?}"));
        }
        below = h.term;
    }
    Ok(Some(v))
}

fn read_evidence(text: &str) -> Result<Evidence, String> {
    let mut words = text.split(' ');
    let needs_eligibility = match words.next() {
        Some("m3") => true,
        Some("m2") => false,
        other => return Err(format!("no mechanism: {other:?}")),
    };
    let voters = words.map(read_voter).collect::<Result<Vec<_>, _>>()?;
    if voters.len() != 3 && voters.len() != 5 {
        return Err(format!("{} voters", voters.len()));
    }
    Ok(Evidence {
        needs_eligibility,
        voters,
    })
}

// ----- the verdict -------------------------------------------------------------------------------

/// A deliberate fault: of a voter or the leader (the first three), of the reconciliation (the
/// others), or of what the rule rests on (the last).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fault {
    /// L2994, §7.6 L2716: the record of eligibility is written with the write that it covers, before
    /// the validation.
    RecordBeforeValidation,
    /// L2992, §7.6 L2710: the fence is checked before the write alone, and the write counts as soon as
    /// it is durable.
    CheckBeforeWrite,
    /// L2993, §7.6 L2711: a write whose validation failed is acknowledged later, when a heartbeat, a
    /// retransmission or a restart finds its bytes in the log.
    ReportFailedWrite,
    /// L2996, §7.6 L2717: an entry is taken as committed because a majority stores its bytes.
    BytesAreCommitted,
    /// L2995, §7.6 L2717: a stored entry that no record of eligibility covers is taken as never
    /// counted.
    UnrecordedNeverCounted,
    /// L2997, its first half, §7.6 L2719: an entry of an earlier term is taken as committed on a count
    /// of the voters that hold it.
    EarlierTermByCount,
    /// §7.6 L2740: a wiped voter is counted as an intact voter with an empty log.
    WipedIsEmpty,
    /// §7.6 L2736: a copy taken before the voter stopped is counted as the voter read.
    EarlyCopyIsRead,
    /// Not in §7.8's list; §2.1 L904: a voter that was rebuilt and does not hold yet again what it
    /// acknowledged is counted as an intact voter.
    RebuiltIsIntact,
    /// Not in §7.8's list: a copy's cut is taken as showing that the voter's own log is committed up
    /// to it, where another voter made the copy.
    CutCoversOwnLog,
    /// Not in §7.8's list: an index that a voter's applied state covers is taken as showing that a stored
    /// entry there is another than the committed one, although nothing shows the committed one's term.
    CutRefutes,
    /// Not in §7.8's list; finding 52: what the copy of a voter lacks that was rebuilt, and is not whole
    /// yet, is counted as lack.
    RebuiltCopyLacks,
    /// Not in §7.8's list; finding 52: a copy that lacks a key is counted as lack for an entry after its
    /// cut as well.
    EarlierCutLacks,
    /// Not in §7.8's list: a voter compares a candidate's log with the eligible part of its own log
    /// alone, and not with all that it stores. L1698's rule rests on the comparison with all of it.
    VoteByEligible,
}

/// What the evidence shows (§6.4.4, L1764 to L1773).
fn judge(e: &Evidence) -> Verdicts {
    judge_with(e, None)
}

fn judge_with(e: &Evidence, fault: Option<Fault>) -> Verdicts {
    let empty = Readable::default();
    let read: Vec<&Readable> = e
        .voters
        .iter()
        .filter_map(|v| match v {
            None if fault == Some(Fault::WipedIsEmpty) => Some(&empty),
            v => v.as_ref(),
        })
        .collect();
    let majority = e.majority();
    let mut entries: BTreeMap<(u8, u8), Keys> = BTreeMap::new();
    for v in &read {
        for (i, h) in (v.base + 1..).zip(&v.log) {
            *entries.entry((i, h.term)).or_default() |= h.key;
        }
    }

    // "Shown committed, by Raft's own rule" (L1769): a majority accepted the entry from the leader of
    // the entry's own term, each with its write shown eligible under mechanisms 1 and 3.
    let counted = |v: &Readable, i: u8, t: u8| {
        let eligible = !e.needs_eligibility
            || fault == Some(Fault::BytesAreCommitted)
            || v.eligible_through() >= i;
        let own_term = |h: &Held| h.accepted == t || fault == Some(Fault::EarlierTermByCount);
        eligible && v.get(i).is_some_and(|h| h.term == t && own_term(h))
    };
    let mut shown: BTreeSet<(u8, u8)> = entries
        .keys()
        .copied()
        .filter(|&(i, t)| read.iter().filter(|v| counted(v, i, t)).count() >= majority)
        .collect();
    // "Shown committed, by state made from it" (L1767), of one voter: what lies at its base, and what
    // its commit position covers. Its copy's cut shows an index committed, and not which entry: another
    // voter may have made the copy.
    for v in &read {
        if v.base > 0 {
            shown.insert((v.base, v.base_term));
        }
        let mut covered = v.commit;
        if fault == Some(Fault::CutCoversOwnLog) {
            covered = covered.max(v.applied().min(v.last()));
        }
        if let Some(h) = v.get(covered) {
            shown.insert((covered, h.term));
        }
    }
    // Every entry before a committed one is committed, in every log that holds that one (L1769; Raft's
    // log matching).
    loop {
        let before = shown.len();
        for v in &read {
            let through = (v.base..=v.last())
                .rev()
                .find(|&i| v.term_at(i).is_some_and(|t| shown.contains(&(i, t))));
            for i in v.base.max(1)..=through.unwrap_or(0) {
                shown.extend(v.term_at(i).map(|t| (i, t)));
            }
        }
        if shown.len() == before {
            break;
        }
    }
    let committed = shown
        .iter()
        .map(|&(i, _)| i)
        .chain(read.iter().map(|v| v.applied()))
        .max()
        .unwrap_or(0);

    // "Shown not committed" (L1770): those that hold it, in their logs or in their applied state, with
    // those that could not be read, are fewer than a majority.
    let holds = |v: &Readable, i: u8, t: u8| {
        let logged = v.term_at(i) == Some(t)
            && (fault != Some(Fault::UnrecordedNeverCounted) || v.eligible_through() >= i);
        let known = || shown.range((i, 0)..=(i, u8::MAX)).next().is_some();
        logged || (i <= v.applied() && (shown.contains(&(i, t)) || !known()))
    };
    let silent = |v: &Option<Readable>| match v {
        None => fault != Some(Fault::WipedIsEmpty),
        Some(v) => v.rebuilt && fault != Some(Fault::RebuiltIsIntact),
    };
    // Whether a voter holds, in its applied state, an entry that its log does not show, its own copy tells
    // for the entry's key (finding 52). A copy whose cut is before the entry shows nothing of it.
    let lacks = |v: &Readable, i: u8, t: u8, key: Keys| {
        v.copy.is_some_and(|(cut, table)| {
            let tells = if i <= cut {
                v.term_at(i) != Some(t)
            } else {
                fault == Some(Fault::EarlierCutLacks)
            };
            tells && table & key == 0
        })
    };
    // How many voters hold the entry, may hold it, or could not be read: with what their copies tell of
    // `key`, or, without one, by their logs and applied indexes alone.
    let possible = |i: u8, t: u8, key: Option<Keys>| {
        let may_hold = |v: &&Option<Readable>| match (v, key) {
            (Some(read), Some(key)) if lacks(read, i, t, key) => {
                silent(v) && fault != Some(Fault::RebuiltCopyLacks)
            }
            _ => silent(v) || v.as_ref().is_some_and(|v| holds(v, i, t)),
        };
        e.voters.iter().filter(may_hold).count()
    };
    let beside = |i: u8, t: u8| {
        let mut there = shown.range((i, 0)..=(i, u8::MAX));
        there.any(|&(_, other)| other != t)
    };
    let sign = |i: u8, t: u8| {
        if shown.contains(&(i, t)) {
            return Sign::Committed;
        }
        // "Shown not committed, by another entry" (finding 45): an entry of another term is shown
        // committed at the index, or beside an entry before it in a log that holds it. An index covered
        // by a copy, or lying below a base, shows no term.
        let another = beside(i, t)
            || read
                .iter()
                .filter(|v| v.get(i).is_some_and(|h| h.term == t))
                .any(|v| (v.base + 1..i).any(|j| v.term_at(j).is_some_and(|u| beside(j, u))))
            || fault == Some(Fault::CutRefutes)
                && read
                    .iter()
                    .any(|v| i <= v.applied() && v.term_at(i).is_none());
        if another || possible(i, t, None) < majority {
            Sign::NotCommitted
        } else {
            Sign::Open
        }
    };
    let signs: Vec<(u8, u8, Sign)> = entries.keys().map(|&(i, t)| (i, t, sign(i, t))).collect();

    // Evidence that Raft allows no history to leave: one of the voters read is not what the record of
    // what was kept says (L1676), and nobody can tell which. Two entries shown committed at one index, or
    // a later one in a lower term, whose own log has another entry at the first one's index (finding 47);
    // two entries of one index and term that differ; a commit that a majority cannot have held, since a
    // voter loses what it acknowledged only to its checkpoint or in a rebuild.
    let two_committed = shown
        .iter()
        .zip(shown.iter().skip(1))
        .any(|(a, b)| a.0 == b.0 || a.1 > b.1);
    let differ = entries.values().any(|k| k.count_ones() > 1)
        || read.iter().any(|v| {
            (v.base + 1..)
                .zip(&v.log)
                .any(|(i, h)| h.key != entries[&(i, h.term)])
        });
    let reach = |i: u8| {
        e.voters
            .iter()
            .filter(|v| silent(v) || v.as_ref().is_some_and(|v| v.last().max(v.applied()) >= i))
            .count()
    };
    let refused = two_committed
        || differ
        || shown.iter().any(|&(i, t)| possible(i, t, None) < majority)
        || read.iter().any(|v| reach(v.applied()) < majority);

    // "From entries to keys" (L1772). What shows a key completed goes first. Then every entry that
    // carries the key must be shown not committed, by its own sign or, for this key, by the same count
    // with what the voters' own copies tell (finding 52).
    let unnamed = if e.voters.iter().filter(|v| silent(v)).count() < majority {
        Sign::NotCommitted
    } else {
        Sign::Open
    };
    let tables = read.iter().fold(0, |k, v| k | v.copy.map_or(0, |c| c.1));
    let named = e.named();
    let mut by_copies = 0;
    let mut keys = Vec::new();
    for k in (0..26).map(|k| 1 << k).filter(|k| named & k != 0) {
        let carried = || signs.iter().filter(|x| entries[&(x.0, x.1)] & k != 0);
        let refuted = |&(i, t, sign): &(u8, u8, Sign)| {
            sign == Sign::NotCommitted || possible(i, t, Some(k)) < majority
        };
        let sign = if tables & k != 0 || carried().any(|x| x.2 == Sign::Committed) {
            Sign::Committed
        } else if carried().all(|x| x.2 == Sign::NotCommitted) {
            unnamed
        } else if unnamed == Sign::NotCommitted && carried().all(refuted) {
            by_copies |= k;
            Sign::NotCommitted
        } else {
            Sign::Open
        };
        keys.push((k, sign));
    }
    Verdicts {
        refused,
        committed,
        entries: signs,
        keys,
        by_copies,
        unnamed,
    }
}

/// The rule that finding 52 turns down, for the comparison: one copy is enough. A copy is state made from
/// committed entries, so one with its cut at or after an entry, and without the entry's key, proves by
/// logic alone that the entry is not committed. But then one altered disk outweighs any number of
/// others that hold the entry.
fn one_copy_is_enough(e: &Evidence, key: Keys) -> Sign {
    let verdicts = judge(e);
    let sign = verdicts.of(key);
    let lacks = |v: &Readable, i: u8| {
        !v.rebuilt
            && v.copy
                .is_some_and(|(cut, table)| i <= cut && table & key == 0)
    };
    let refuted = |&(i, t, sign): &(u8, u8, Sign)| {
        sign == Sign::NotCommitted
            || !e.carries(i, t, key)
            || e.voters.iter().flatten().any(|v| lacks(v, i))
    };
    if sign == Sign::Open
        && verdicts.unnamed == Sign::NotCommitted
        && verdicts.entries.iter().all(refuted)
    {
        return Sign::NotCommitted;
    }
    sign
}

// ----- the model's state -------------------------------------------------------------------------

/// The longest log, and the most terms, of any configuration.
const LONGEST: usize = 3;
const TERMS: usize = 3;

/// A log of the model: what follows `base`, in a form that hashes fast. Unused places are zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Log {
    base: u8,
    base_term: u8,
    len: u8,
    at: [Held; LONGEST],
}

impl Log {
    fn last(&self) -> u8 {
        self.base + self.len
    }

    fn get(&self, index: u8) -> Option<&Held> {
        let k = index.checked_sub(self.base + 1)?;
        self.at[..usize::from(self.len)].get(usize::from(k))
    }

    fn term_at(&self, index: u8) -> Option<u8> {
        if index == self.base {
            return Some(self.base_term);
        }
        self.get(index).map(|h| h.term)
    }

    fn last_term(&self) -> u8 {
        self.term_at(self.last()).unwrap_or(0)
    }

    fn entries(&self) -> impl Iterator<Item = (u8, &Held)> {
        (self.base + 1..).zip(&self.at[..usize::from(self.len)])
    }

    /// The keys of the entries up to `index`.
    fn keys_through(&self, index: u8) -> Keys {
        self.entries()
            .take_while(|(i, _)| *i <= index)
            .fold(0, |k, (_, h)| k | h.key)
    }

    fn push(&mut self, h: Held) {
        self.at[usize::from(self.len)] = h;
        self.len += 1;
    }

    /// Drops the entries from `index` on.
    fn truncate(&mut self, index: u8) {
        while self.len > 0 && self.last() >= index {
            self.len -= 1;
            self.at[usize::from(self.len)] = Held::default();
        }
    }

    /// Drops the entries up to `index`, which the log holds.
    fn compact(&mut self, index: u8) {
        let Some(term) = self.term_at(index) else {
            return;
        };
        let mut rest = Log {
            base: index,
            base_term: term,
            ..Log::default()
        };
        for (i, h) in self.entries() {
            if i > index {
                rest.push(*h);
            }
        }
        *self = rest;
    }

    /// The highest index at which both logs hold the same entry: they are the same through it.
    /// `None` where they have no index in common that shows it.
    fn matched(&self, other: &Log) -> Option<u8> {
        (self.base.max(other.base)..=self.last().min(other.last()))
            .rev()
            .find(|&i| self.term_at(i) == other.term_at(i))
    }
}

/// A voter: what is on its disk, then what is in its memory alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Voter {
    /// Its durable state is destroyed (§6.4.3, "Wiped").
    gone: bool,
    /// Its log was damaged and is being rebuilt from its peers (§2.1, L904).
    rebuilt: bool,
    term: u8,
    /// It voted in `term`, for the term's one candidate.
    voted: bool,
    log: Log,
    /// The record of eligibility: index and term, and the commit position written with it.
    record: (u8, u8),
    commit: u8,
    /// Its checkpoint: the cut, 0 for none, and the keys whose completions the table holds.
    cut: u8,
    table: Keys,

    /// How far its log is eligible, as it knows it: validated by this process, or covered by the
    /// record that this process found at its start.
    eligible: u8,
    /// How far it knows the log to be committed.
    known: u8,
    /// With the short cuts: every commit position that it can have known at some time, as a set.
    heard: u8,
    leads: bool,
    /// Under [`Fault::CheckBeforeWrite`]: it has checked the fence for its next write.
    checked: bool,
    /// Its checkpoint was damaged: the table lacks what the cut says that it holds, until the voter is
    /// whole again. Nothing on its disk but the mark `rebuilt` says so.
    torn: bool,
}

impl Voter {
    fn adopt(&mut self, term: u8) {
        if term > self.term {
            self.term = term;
            self.voted = false;
            self.leads = false;
        }
    }

    /// How far its log is eligible after a restart: as far as its record covers it.
    fn recorded(&self) -> u8 {
        let (i, t) = self.record;
        if self.log.term_at(i) == Some(t) {
            i
        } else {
            self.log.base
        }
    }

    /// What is on its disk of what reconciliation reads, and nothing else.
    fn disk(&self) -> Voter {
        Voter {
            term: 0,
            voted: false,
            eligible: 0,
            known: 0,
            heard: 0,
            leads: false,
            checked: false,
            torn: false,
            ..*self
        }
    }

    /// What reconciliation reads of it.
    fn read(&self) -> Option<Readable> {
        if self.gone {
            return None;
        }
        Some(Readable {
            rebuilt: self.rebuilt,
            base: self.log.base,
            base_term: self.log.base_term,
            log: self.log.entries().map(|(_, h)| *h).collect(),
            eligible: (self.record.0 > 0).then_some(self.record),
            commit: self.commit.min(self.log.last()),
            copy: (self.cut > 0).then_some((self.cut, self.table)),
        })
    }
}

/// A candidacy: who stands, and the end of its log as its request for votes states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Bid {
    by: u8,
    last: (u8, u8),
}

/// The network and the ghost of one term.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct TermState {
    bid: Option<Bid>,
    /// The votes granted, as a set of voters.
    grants: u8,
    /// The term has a leader, and `sent` is its log: every message that it sent can still arrive.
    led: bool,
    sent: Log,
    /// The highest commit position that the leader has told anyone.
    told: u8,
    /// With the short cuts: every one that it can have told, as a set.
    said: u8,
}

/// The state of a group of `N` voters. Term `t` stands at `terms[t - 1]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct State<const N: usize> {
    fenced: bool,
    voters: [Voter; N],
    terms: [TermState; TERMS],
    /// The highest entry of the term's own that each voter has reported to the term's leader.
    reported: [[u8; N]; TERMS],
    /// Ghost: the highest entry of the term's own that each voter held as eligible, accepted from
    /// the term's leader. Without a fault it is what the voter has reported.
    held: [[u8; N]; TERMS],
    wipes: u8,
    checkpoints: u8,
    /// Under [`Fault::EarlyCopyIsRead`]: a voter's state as a copy took it before the fence.
    early: Option<(u8, Voter)>,
    /// Ghost: a leader has learned after the fence that an entry is committed.
    late: bool,
    /// Ghost: the properties that the evidence of this state breaks ([`V1`] and the others).
    broken: u8,
}

const V1: u8 = 1;
const V2: u8 = 2;
const V3: u8 = 4;
const V5: u8 = 8;

/// What is committed, as the ghost knows it: for each index the terms of the committed entries, as a
/// set (one, unless [`ONE`] is broken), and their keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Truth {
    at: [u8; LONGEST + 1],
    keys: Keys,
}

impl Truth {
    fn holds(&self, index: u8, term: u8) -> bool {
        self.at[usize::from(index)] & (1 << term) != 0
    }

    fn last(&self) -> u8 {
        (1..=LONGEST as u8)
            .rev()
            .find(|&i| self.at[usize::from(i)] != 0)
            .unwrap_or(0)
    }

    fn add(&mut self, log: &Log, through: u8) {
        if through == 0 {
            return;
        }
        for i in log.base.max(1)..=through {
            if let Some(t) = log.term_at(i) {
                self.at[usize::from(i)] |= 1 << t;
            }
        }
        self.keys |= log.keys_through(through);
    }
}

impl<const N: usize> State<N> {
    /// "If a majority of that kind held an entry as eligible before the fence, the entry was
    /// committed in the old lineage before the fence" (L1698), and every entry before it with it.
    fn committed(&self) -> Truth {
        let mut truth = Truth::default();
        for (t, term) in self.terms.iter().enumerate() {
            truth.add(&term.sent, highest(&term.sent, t as u8 + 1, &self.held[t]));
        }
        truth
    }

    /// What the leaders have taken as committed and told their callers.
    fn answered(&self) -> Truth {
        let mut told = Truth::default();
        for term in &self.terms {
            told.add(&term.sent, term.told);
        }
        told
    }

    /// The same state with voters 1 and 2 exchanged.
    fn exchanged(&self) -> State<N> {
        let mut s = *self;
        s.voters.swap(1, 2);
        for t in 0..TERMS {
            s.reported[t].swap(1, 2);
            s.held[t].swap(1, 2);
            let term = &mut s.terms[t];
            term.grants = term.grants & !6 | (term.grants & 2) << 1 | (term.grants & 4) >> 1;
            if let Some(bid) = &mut term.bid
                && bid.by > 0
            {
                bid.by = 3 - bid.by;
            }
        }
        s
    }

    fn evidence(&self, cfg: &Config) -> Evidence {
        let mut voters: Vec<Option<Readable>> = self.voters.iter().map(Voter::read).collect();
        if let Some((v, copy)) = &self.early {
            voters[usize::from(*v)] = copy.read();
        }
        Evidence {
            needs_eligibility: !cfg.mechanism_2,
            voters,
        }
    }
}

/// The highest entry of `term` itself in its leader's log `sent` that a majority of `of` reaches: an
/// entry of an earlier term is committed through such a one alone (L1698).
fn highest<const N: usize>(sent: &Log, term: u8, of: &[u8; N]) -> u8 {
    sent.entries()
        .filter(|(i, h)| h.term == term && of.iter().filter(|&r| r >= i).count() > N / 2)
        .map(|(i, _)| i)
        .max()
        .unwrap_or(0)
}

// ----- the configurations ------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Config {
    name: &'static str,
    /// Mechanism 2: a stored write is a valid write, and no voter takes a step after the fence.
    mechanism_2: bool,
    terms: u8,
    /// The longest log, the proposals in all, and the letters that they may carry.
    longest: u8,
    proposals: u8,
    letters: u8,
    /// The group starts with this many entries that every voter holds as committed.
    common: u8,
    /// How many voters may lose all that they have on disk, before the fence or after it.
    wipes: u8,
    /// Judge every state with every set of voters unread as well. A voter wiped before the fence did
    /// what a voter does that takes no further step, so this has every wipe in it.
    any_unread: bool,
    /// How many voters may be in a rebuild at one time.
    rebuilds: u8,
    /// A voter's checkpoint may be damaged as well, of which its manifest is left, with the cut.
    torn: bool,
    /// How many checkpoints the voters may make in all; a voter that takes its leader's makes none.
    checkpoints: u8,
    /// Every step of its own, and every step but a validation after the fence as well: a stalled write
    /// reaches its disk, a record is written, a voter restarts, a leader learns late. Without it the
    /// short cuts of the head comment are taken, which lose no evidence and no truth.
    every_step: bool,
    fault: Option<Fault>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Action {
    /// The leader of a term puts an entry with this key's bit, or none, behind its log, and sends it.
    Propose {
        term: u8,
        key: Keys,
    },
    /// The same, and the entry's first write, at this voter.
    ProposeTo {
        term: u8,
        key: Keys,
        voter: u8,
    },
    /// The durable write of the next entry that a term's leader sent and the voter lacks, over
    /// whatever the voter has at its index. A leader writes its own entries so as well.
    WriteEntry {
        voter: u8,
        from: u8,
    },
    /// The voter validates the fence for everything that is on its disk, and reports it.
    Validate {
        voter: u8,
    },
    /// The durable write of the record of eligibility: how far the log is eligible as the voter knows
    /// it, and a commit position that it knows.
    WriteRecord {
        voter: u8,
        eligible: u8,
        commit: u8,
    },
    /// A heartbeat finds entries in the log that the voter takes as eligible, and it reports them.
    Report {
        voter: u8,
    },
    /// The leader counts the reports, takes its entries as committed, and answers their callers.
    Commit {
        term: u8,
    },
    /// The voter learns from a term's leader how far the log is committed.
    Learn {
        voter: u8,
        from: u8,
    },
    Checkpoint {
        voter: u8,
        cut: u8,
    },
    /// The voter drops its log's entries through an index that its checkpoint covers.
    Compact {
        voter: u8,
        through: u8,
    },
    /// The voter takes its leader's checkpoints, and begins its log after the least of their cuts.
    Install {
        voter: u8,
        from: u8,
        base: u8,
    },
    /// The voter stands for the next term: the durable write of that term and of its own vote.
    Stand {
        voter: u8,
    },
    /// The durable write of a vote for the term's candidate.
    Vote {
        voter: u8,
        term: u8,
    },
    Lead {
        term: u8,
    },
    /// The voter's process stops and starts again: what was in memory alone is lost.
    Restart {
        voter: u8,
    },
    Wipe {
        voter: u8,
    },
    /// The voter finds its log damaged and starts to rebuild it. Its term and its vote are kept.
    Damage {
        voter: u8,
    },
    /// The voter finds its checkpoint damaged as well. The manifest verifies, with its cut, and the
    /// table is gone.
    DamageCopy {
        voter: u8,
    },
    /// The voter holds its leader's log as far as that log reaches now.
    Rebuilt {
        voter: u8,
    },
    Fence,
    /// Under [`Fault::CheckBeforeWrite`]: the voter checks the fence for its next write.
    Check {
        voter: u8,
    },
    /// Under [`Fault::EarlyCopyIsRead`]: someone copies the voter's storage while it runs.
    CopyEarly {
        voter: u8,
    },
}

/// For one evidence: the verdicts, and which truths the histories that lead to it have shown, as sets
/// of the entries and of the keys that it lists.
struct Seen {
    verdicts: Verdicts,
    entries: [u32; 2],
    keys: [u32; 2],
}

/// Every distinct evidence, up to the voters' names, in 64 parts.
type Collected = Arc<Vec<Mutex<HashMap<Evidence, Seen>>>>;

/// The voters' disks in ascending order, what is committed, and the keys answered `Committed`.
type Judged<const N: usize> = HashMap<([Voter; N], Truth, Keys), u8>;

struct Group<const N: usize> {
    cfg: Config,
    seen: Collected,
    judged: Vec<Mutex<Judged<N>>>,
}

fn hash_of<T: Hash>(value: &T) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

impl<const N: usize> Group<N> {
    fn new(cfg: Config) -> Group<N> {
        Group {
            cfg,
            seen: Arc::new((0..64).map(|_| Mutex::new(HashMap::new())).collect()),
            judged: (0..64).map(|_| Mutex::new(HashMap::new())).collect(),
        }
    }

    fn has(&self, fault: Fault) -> bool {
        self.cfg.fault == Some(fault)
    }

    /// Judges what the state's voters show, with every set of them unread, and answers which
    /// properties the verdicts break.
    fn judge(&self, s: &State<N>) -> u8 {
        let truth = s.committed();
        let answered = s.answered().keys;
        let mut voters = s.voters;
        if let Some((v, copy)) = s.early {
            voters[usize::from(v)] = copy;
        }
        let mut disks = voters.map(|v| v.disk());
        disks.sort_unstable();
        // The judgement is a function of these three: nothing else is computed again.
        let known = (disks, truth, answered);
        let part = &self.judged[(hash_of(&known) % 64) as usize];
        if let Some(&broken) = part.lock().expect("the judgements").get(&known) {
            return broken;
        }
        let read = disks.map(|v| v.read());
        let mut broken = 0;
        for unread in 0..1u32 << N {
            if !self.cfg.any_unread && unread > 0 {
                break;
            }
            let mut voters: Vec<Option<Readable>> = (0..N)
                .map(|v| read[v].clone().filter(|_| unread & 1 << v == 0))
                .collect();
            voters.sort_unstable();
            broken |= self.compare(
                Evidence {
                    needs_eligibility: !self.cfg.mechanism_2,
                    voters,
                },
                &truth,
                answered,
            );
        }
        part.lock().expect("the judgements").insert(known, broken);
        broken
    }

    /// Compares the verdicts on one evidence with what is true, and collects the truth beside the
    /// evidence for (V4).
    fn compare(&self, evidence: Evidence, truth: &Truth, answered: Keys) -> u8 {
        let mut part = self.seen[(hash_of(&evidence) % 64) as usize]
            .lock()
            .expect("the evidence");
        let named = evidence.named();
        let fault = self.cfg.fault;
        let seen = part.entry(evidence).or_insert_with_key(|e| Seen {
            verdicts: judge_with(e, fault),
            entries: [0; 2],
            keys: [0; 2],
        });
        let mut broken = 0;
        if seen.verdicts.committed > truth.last() {
            broken |= V1;
        }
        if seen.verdicts.refused && fault.is_none() {
            broken |= V5;
        }
        for (k, &(i, t, sign)) in seen.verdicts.entries.iter().enumerate() {
            let committed = truth.holds(i, t);
            seen.entries[usize::from(committed)] |= 1 << k;
            broken |= match sign {
                Sign::Committed if !committed => V1,
                Sign::NotCommitted if committed => V2,
                _ => 0,
            };
        }
        for (k, &(key, sign)) in seen.verdicts.keys.iter().enumerate() {
            let admitted = truth.keys & key != 0;
            seen.keys[usize::from(admitted)] |= 1 << k;
            broken |= match sign {
                Sign::Committed if !admitted => V1,
                Sign::NotCommitted if admitted => V2,
                _ => 0,
            };
            if sign == Sign::NotCommitted && answered & key != 0 {
                broken |= V3;
            }
        }
        if seen.verdicts.unnamed == Sign::NotCommitted {
            if truth.keys & !named != 0 {
                broken |= V2;
            }
            if answered & !named != 0 {
                broken |= V3;
            }
        }
        broken
    }

    /// The voter's log and vote are eligible as they stand: what follows from it for the ghost, and,
    /// where it reports, for the leaders.
    fn eligible(s: &mut State<N>, v: usize, ghost: bool, reports: bool) {
        let voter = s.voters[v];
        for (i, h) in voter.log.entries() {
            if h.accepted == h.term && i <= voter.eligible {
                let t = usize::from(h.term) - 1;
                if ghost {
                    s.held[t][v] = s.held[t][v].max(i);
                }
                if reports {
                    s.reported[t][v] = s.reported[t][v].max(i);
                }
            }
        }
    }

    /// The letters that this leader may propose under: one that no log of its term holds (a key is
    /// admitted once), and the next new one.
    fn proposable(&self, s: &State<N>, term: &TermState) -> Vec<Keys> {
        let used = s
            .terms
            .iter()
            .fold(0, |k, t| k | t.sent.keys_through(LONGEST as u8));
        let by = term.bid.map_or(0, |b| usize::from(b.by));
        let own = term.sent.keys_through(LONGEST as u8) | s.voters[by].table;
        let mut keys = vec![0];
        for k in 0..self.cfg.letters {
            let key = 1 << k;
            if own & key == 0 {
                keys.push(key);
            }
            if used & key == 0 {
                break;
            }
        }
        keys
    }

    /// The term's leader, where it is up and still leads.
    fn leader(s: &State<N>, term: &TermState, t: u8) -> Option<usize> {
        let by = usize::from(term.bid?.by);
        let v = &s.voters[by];
        (term.led && v.leads && v.term == t && !v.gone).then_some(by)
    }

    fn step(&self, last: &State<N>, action: Action) -> Option<State<N>> {
        let mut s = *last;
        match action {
            Action::Propose { term, key } | Action::ProposeTo { term, key, .. } => {
                s.terms[usize::from(term) - 1].sent.push(Held {
                    term,
                    accepted: 0,
                    key,
                });
                if let Action::ProposeTo { voter, .. } = action {
                    return self.step(&s, Action::WriteEntry { voter, from: term });
                }
            }
            Action::WriteEntry { voter, from } => {
                let sent = s.terms[usize::from(from) - 1].sent;
                let v = &mut s.voters[usize::from(voter)];
                v.adopt(from);
                let i = v.log.matched(&sent)? + 1;
                let h = *sent.get(i)?;
                v.log.truncate(i);
                v.log.push(Held {
                    accepted: from,
                    ..h
                });
                v.eligible = v.eligible.min(i - 1);
                if self.has(Fault::RecordBeforeValidation) {
                    v.record = (i, h.term);
                }
                if self.cfg.mechanism_2 {
                    v.eligible = i;
                    Self::eligible(&mut s, usize::from(voter), true, true);
                } else if self.has(Fault::CheckBeforeWrite) && v.checked {
                    v.checked = false;
                    v.eligible = i;
                    // Before the fence the write counts for the ghost as if it had been validated.
                    Self::eligible(&mut s, usize::from(voter), !last.fenced, true);
                }
            }
            Action::Validate { voter } => {
                let v = &mut s.voters[usize::from(voter)];
                v.eligible = v.log.last();
                Self::eligible(&mut s, usize::from(voter), true, true);
                Self::grant(&mut s, usize::from(voter));
            }
            Action::WriteRecord {
                voter,
                eligible,
                commit,
            } => {
                let v = &mut s.voters[usize::from(voter)];
                // Less than it holds as eligible: it has restarted, and leads no more.
                v.leads &= eligible == v.eligible;
                if !self.has(Fault::RecordBeforeValidation) && !self.cfg.mechanism_2 {
                    v.record = match v.log.term_at(eligible) {
                        Some(t) if eligible > 0 => (eligible, t),
                        _ => v.record,
                    };
                }
                v.commit = commit;
            }
            Action::Report { voter } => {
                let v = &mut s.voters[usize::from(voter)];
                if self.has(Fault::ReportFailedWrite) && last.fenced {
                    v.eligible = v.log.last();
                }
                Self::eligible(&mut s, usize::from(voter), false, true);
            }
            Action::Commit { term } => {
                Self::commit(&mut s, term)?;
                s.late |= last.fenced;
            }
            Action::Learn { voter, from } => Self::learn(&mut s, usize::from(voter), from)?,
            Action::Checkpoint { voter, cut } => {
                let v = &mut s.voters[usize::from(voter)];
                v.table |= v.log.keys_through(cut);
                v.cut = cut;
                s.checkpoints += 1;
            }
            Action::Compact { voter, through } => {
                let v = &mut s.voters[usize::from(voter)];
                v.log.compact(through);
                v.eligible = v.eligible.max(through);
            }
            Action::Install { voter, from, base } => {
                let by = Self::leader(&s, &s.terms[usize::from(from) - 1], from)?;
                let leader = s.voters[by];
                let v = &mut s.voters[usize::from(voter)];
                v.adopt(from);
                let term = leader.log.term_at(base)?;
                if v.log.term_at(base) == Some(term) {
                    // What follows is kept until the leader's entries replace it.
                    v.log.compact(base);
                    v.eligible = v.eligible.max(base);
                } else {
                    v.log = Log {
                        base,
                        base_term: term,
                        ..Log::default()
                    };
                    v.eligible = base;
                }
                v.known = v.known.max(base);
                v.heard |= 1 << base;
                v.cut = v.cut.max(leader.cut);
                v.table |= leader.table;
            }
            Action::Stand { voter } => {
                let v = &mut s.voters[usize::from(voter)];
                v.adopt(v.term + 1);
                v.voted = true;
                s.terms[usize::from(v.term) - 1].bid = Some(Bid {
                    by: voter,
                    last: (v.log.last_term(), v.log.last()),
                });
                if self.cfg.mechanism_2 {
                    Self::grant(&mut s, usize::from(voter));
                }
            }
            Action::Vote { voter, term } => {
                let v = &mut s.voters[usize::from(voter)];
                v.adopt(term);
                v.voted = true;
                if self.cfg.mechanism_2 {
                    Self::grant(&mut s, usize::from(voter));
                } else if !self.cfg.every_step {
                    return self.step(&s, Action::Validate { voter });
                }
            }
            Action::Lead { term } => Self::lead(&mut s, term)?,
            Action::Restart { voter } => {
                let v = &mut s.voters[usize::from(voter)];
                v.eligible = if self.cfg.mechanism_2 {
                    v.log.last()
                } else {
                    v.recorded()
                };
                v.known = v.commit.max(v.log.base);
                v.leads = false;
                v.checked = false;
            }
            Action::Wipe { voter } => {
                s.voters[usize::from(voter)] = Voter {
                    gone: true,
                    ..Voter::default()
                };
                s.wipes += 1;
            }
            Action::Damage { voter } | Action::DamageCopy { voter } => {
                let torn = matches!(action, Action::DamageCopy { .. });
                let v = &mut s.voters[usize::from(voter)];
                *v = Voter {
                    rebuilt: true,
                    term: v.term,
                    voted: v.voted,
                    cut: if torn { v.cut } else { 0 },
                    torn,
                    ..Voter::default()
                };
            }
            Action::Rebuilt { voter } => {
                let v = &mut s.voters[usize::from(voter)];
                v.rebuilt = false;
                if v.torn {
                    // It has applied its log again, after what its leader's checkpoints gave it.
                    v.table |= v.log.keys_through(v.cut);
                    v.torn = false;
                }
            }
            Action::Fence => s.fenced = true,
            Action::Check { voter } => s.voters[usize::from(voter)].checked = true,
            Action::CopyEarly { voter } => {
                s.early = Some((voter, s.voters[usize::from(voter)]));
            }
        }
        if !self.cfg.every_step && !s.fenced {
            Self::settle(&mut s);
        }
        for v in &mut s.voters {
            // A position that the voter has written it need not choose again.
            let cut = if self.cfg.checkpoints > 0 {
                v.cut
            } else {
                v.commit
            };
            v.heard &= if self.cfg.every_step {
                0
            } else {
                u8::MAX << (v.commit.min(cut) + 1)
            };
        }
        if self.cfg.every_step {
            s.terms.iter_mut().for_each(|t| t.said = 0);
        }
        if s.fenced {
            s.broken = self.judge(&s);
        }
        if self.cfg.fault.is_none() && N == 3 {
            let other = s.exchanged();
            if hash_of(&other) < hash_of(&s) {
                s = other;
            }
        }
        (s != *last).then_some(s)
    }

    fn commit(s: &mut State<N>, term: u8) -> Option<()> {
        let t = usize::from(term) - 1;
        let by = Self::leader(s, &s.terms[t], term)?;
        let through = highest(&s.terms[t].sent, term, &s.reported[t]);
        s.terms[t].told = s.terms[t].told.max(through);
        Self::learn(s, by, term)
    }

    fn learn(s: &mut State<N>, voter: usize, from: u8) -> Option<()> {
        let term = s.terms[usize::from(from) - 1];
        let (sent, told) = (term.sent, term.told);
        let v = &mut s.voters[voter];
        v.adopt(from);
        let own = v.log.matched(&sent).unwrap_or(0);
        v.known = v.known.max(told.min(own));
        for position in (0..=LONGEST as u8).filter(|p| term.said & 1 << p != 0) {
            v.heard |= 1 << position.min(own);
        }
        Some(())
    }

    /// Whether the term's candidate has been elected and does not lead yet.
    fn elected(s: &State<N>, t: u8) -> bool {
        let term = &s.terms[usize::from(t) - 1];
        term.bid.is_some_and(|bid| {
            let v = &s.voters[usize::from(bid.by)];
            !term.led
                && term.grants.count_ones() as usize > N / 2
                && v.term == t
                && !v.gone
                && !v.rebuilt
        })
    }

    fn lead(s: &mut State<N>, term: u8) -> Option<()> {
        let t = &mut s.terms[usize::from(term) - 1];
        let v = &mut s.voters[usize::from(t.bid?.by)];
        v.leads = true;
        t.led = true;
        t.sent = v.log;
        t.told = v.known;
        t.said = v.heard | 1 << v.known;
        for h in &mut t.sent.at {
            h.accepted = 0;
        }
        Some(())
    }

    /// The short cuts: a candidate with its votes leads, a leader with its reports commits, and its
    /// voters learn it, all at once. How much of it a voter has learned when it writes its record or
    /// makes its checkpoint is a choice made there.
    fn settle(s: &mut State<N>) {
        for t in 1..=TERMS as u8 {
            if Self::elected(s, t) {
                Self::lead(s, t);
            }
            if Self::commit(s, t).is_some() {
                let term = &mut s.terms[usize::from(t) - 1];
                term.said |= 1 << term.told;
            }
            for v in 0..N {
                if s.voters[v].term == t && !s.voters[v].gone && s.terms[usize::from(t) - 1].led {
                    Self::learn(s, v, t);
                }
            }
        }
    }

    /// The voter's vote is eligible, and it tells the candidate.
    fn grant(s: &mut State<N>, v: usize) {
        if s.voters[v].voted {
            s.terms[usize::from(s.voters[v].term) - 1].grants |= 1 << v;
        }
    }

    fn granted(s: &State<N>, v: usize) -> bool {
        let voter = &s.voters[v];
        !voter.voted || s.terms[usize::from(voter.term) - 1].grants & (1 << v) != 0
    }
}

impl<const N: usize> Model for Group<N> {
    type State = State<N>;
    type Action = Action;

    /// Voter 0 leads term 1 with every vote: the first election, over empty logs, decides nothing
    /// that a verdict could rest on.
    fn init_states(&self) -> Vec<State<N>> {
        let mut terms = [TermState::default(); TERMS];
        terms[0] = TermState {
            bid: Some(Bid {
                by: 0,
                last: (0, 0),
            }),
            grants: (1 << N) - 1,
            led: true,
            ..TermState::default()
        };
        let common = self.cfg.common;
        let mut voter = Voter {
            term: 1,
            voted: true,
            eligible: common,
            known: common,
            record: (common, common.min(1)),
            commit: common,
            ..Voter::default()
        };
        for _ in 0..common {
            let h = Held {
                term: 1,
                accepted: 1,
                key: 0,
            };
            voter.log.push(h);
            terms[0].sent.push(Held { accepted: 0, ..h });
        }
        terms[0].told = common;
        terms[0].said = 1 << common;
        let mut voters = [voter; N];
        voters[0].leads = true;
        let mut all = [[0; N]; TERMS];
        all[0] = [common; N];
        vec![State {
            fenced: false,
            voters,
            terms,
            reported: all,
            held: all,
            wipes: 0,
            checkpoints: 0,
            early: None,
            late: false,
            broken: 0,
        }]
    }

    fn actions(&self, s: &State<N>, out: &mut Vec<Action>) {
        let cfg = &self.cfg;
        let voters = 0..N as u8;
        if s.wipes < cfg.wipes {
            out.extend(
                voters
                    .clone()
                    .filter(|&v| !s.voters[usize::from(v)].gone)
                    .map(|voter| Action::Wipe { voter }),
            );
        }
        if s.fenced && (!cfg.every_step || cfg.mechanism_2) {
            return;
        }
        let rebuilt = s.voters.iter().filter(|v| v.rebuilt).count() as u8;
        let proposed = (1u8..)
            .zip(&s.terms)
            .map(|(t, term)| term.sent.entries().filter(|(_, h)| h.term == t).count() as u8)
            .sum::<u8>()
            - cfg.common;
        for (t, term) in (1u8..).zip(&s.terms) {
            let leader = Self::leader(s, term, t);
            // A proposal that no voter has written changes nothing that anyone reads, so the next one
            // waits until it is written.
            let written = |v: &Voter| v.log.matched(&term.sent) == Some(term.sent.last());
            if leader.is_some()
                && proposed < cfg.proposals
                && term.sent.last() < cfg.longest
                && s.voters.iter().any(written)
            {
                for key in self.proposable(s, term) {
                    if cfg.every_step {
                        out.push(Action::Propose { term: t, key });
                        continue;
                    }
                    for voter in 0..N as u8 {
                        let v = &s.voters[usize::from(voter)];
                        if written(v) && v.term <= t && !v.gone {
                            out.push(Action::ProposeTo {
                                term: t,
                                key,
                                voter,
                            });
                        }
                    }
                }
            }
            if leader.is_some()
                && highest(&term.sent, t, &s.reported[usize::from(t) - 1]) > term.told
            {
                out.push(Action::Commit { term: t });
            }
            if Self::elected(s, t) {
                out.push(Action::Lead { term: t });
            }
        }
        for voter in voters {
            let v = &s.voters[usize::from(voter)];
            if v.gone {
                continue;
            }
            for (t, term) in (1u8..).zip(&s.terms) {
                if t < v.term {
                    continue;
                }
                if term.led
                    && let Some(m) = v.log.matched(&term.sent)
                {
                    if m < term.sent.last() {
                        out.push(Action::WriteEntry { voter, from: t });
                    }
                    if m.min(term.told) > v.known {
                        out.push(Action::Learn { voter, from: t });
                    }
                }
                if let Some(bid) = term.bid
                    && !(t == v.term && v.voted)
                    && !v.rebuilt
                    && bid.last >= self.compared(v)
                {
                    out.push(Action::Vote { voter, term: t });
                }
                if cfg.checkpoints > 0
                    && let Some(by) = Self::leader(s, term, t)
                    && by != usize::from(voter)
                    && s.voters[by].log.base > v.log.base
                {
                    let leader = &s.voters[by];
                    for base in leader.log.base..=leader.cut.min(leader.log.last()) {
                        out.push(Action::Install {
                            voter,
                            from: t,
                            base,
                        });
                    }
                }
            }
            if !s.fenced
                && !cfg.mechanism_2
                && !self.has(Fault::CheckBeforeWrite)
                && (v.eligible < v.log.last() || !Self::granted(s, usize::from(voter)))
            {
                out.push(Action::Validate { voter });
            }
            if self.has(Fault::CheckBeforeWrite) && !s.fenced && !v.checked {
                out.push(Action::Check { voter });
            }
            let faulty = self.has(Fault::ReportFailedWrite) && s.fenced;
            if faulty || self.has(Fault::RecordBeforeValidation) {
                out.push(Action::Report { voter });
            }
            let positions = if cfg.every_step {
                1 << v.known
            } else {
                v.heard
            };
            let positions = (0..=LONGEST as u8).filter(|p| positions & 1 << p != 0);
            let again = std::iter::once(v.commit).filter(|_| !cfg.every_step);
            for commit in positions
                .clone()
                .filter(|p| *p > v.commit || cfg.every_step)
                .chain(again)
            {
                let mut write = |eligible| {
                    out.push(Action::WriteRecord {
                        voter,
                        eligible,
                        commit,
                    });
                };
                write(v.eligible);
                // What it would write if it had restarted, and had learned the commit position again.
                if !cfg.every_step && v.recorded() != v.eligible {
                    write(v.recorded());
                }
            }
            if cfg.every_step {
                out.push(Action::Restart { voter });
            }
            if cfg.checkpoints > 0 && !v.torn {
                for cut in positions.filter(|p| *p > v.cut) {
                    if s.checkpoints < cfg.checkpoints {
                        out.push(Action::Checkpoint { voter, cut });
                    }
                }
                for through in v.log.base + 1..=v.cut.min(v.known) {
                    out.push(Action::Compact { voter, through });
                }
            }
            // A leader stands again once it has restarted.
            if !(v.leads && cfg.every_step)
                && !v.rebuilt
                && v.term < cfg.terms
                && s.terms[usize::from(v.term)].bid.is_none()
            {
                out.push(Action::Stand { voter });
            }
            if rebuilt < cfg.rebuilds {
                out.push(Action::Damage { voter });
                if cfg.torn && v.cut > 0 {
                    out.push(Action::DamageCopy { voter });
                }
            }
            let term = &s.terms[usize::from(v.term) - 1];
            if v.rebuilt
                && Self::leader(s, term, v.term).is_some()
                && v.log.matched(&term.sent) == Some(term.sent.last())
            {
                out.push(Action::Rebuilt { voter });
            }
            if self.has(Fault::EarlyCopyIsRead) && !s.fenced && s.early.is_none() {
                out.push(Action::CopyEarly { voter });
            }
        }
        if !s.fenced {
            out.push(Action::Fence);
        }
    }

    fn next_state(&self, s: &State<N>, action: Action) -> Option<State<N>> {
        self.step(s, action)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(V1_, |_, s: &State<N>| s.broken & V1 == 0),
            Property::always(V2_, |_, s: &State<N>| s.broken & V2 == 0),
            Property::always(V3_, |_, s: &State<N>| s.broken & V3 == 0),
            Property::always(V5_, |_, s: &State<N>| s.broken & V5 == 0),
            Property::always(QUORUM, |_, s: &State<N>| {
                let (told, truth) = (s.answered(), s.committed());
                (1..=LONGEST).all(|i| told.at[i] & !truth.at[i] == 0)
            }),
            Property::always(ONE, |_, s: &State<N>| {
                s.committed().at.iter().all(|t| t.count_ones() <= 1)
            }),
            Property::sometimes(W_LATE, |_, s: &State<N>| s.late),
        ]
    }
}

const V1_: &str = "(V1) shown committed only what a majority held as eligible";
const V2_: &str = "(V2) shown not committed only what no majority held as eligible";
const V3_: &str = "(V3) no key answered Committed is proved not admitted";
const V5_: &str = "(V5) no evidence that a history leaves is refused";
const QUORUM: &str = "(Q) no leader commits what no majority held as eligible at the fence";
const ONE: &str = "(O) one committed entry at an index";
const W_LATE: &str = "witness: a leader learns after the fence of a quorum before it";

impl<const N: usize> Group<N> {
    /// The end of the log that a voter compares with a candidate's (Raft's election restriction):
    /// all that it stores, validated or not.
    fn compared(&self, v: &Voter) -> (u8, u8) {
        if self.has(Fault::VoteByEligible) {
            return (v.log.term_at(v.eligible).unwrap_or(0), v.eligible);
        }
        (v.log.last_term(), v.log.last())
    }
}

/// What Raft's rules show of an evidence's entries besides what the verdict uses: for an entry, whether
/// it is committed, and the kind of reasoning that shows it.
struct Beyond<'a> {
    e: &'a Evidence,
    read: Vec<&'a Readable>,
    shown: BTreeMap<(u8, u8), (bool, &'static str)>,
}

const ANOTHER: &str =
    "another entry is committed at its index, or at that of an entry before it in its log";
const LATER: &str =
    "an entry of a later leader stands at its index, which holds all that is committed";
const FALLING: &str = "a base above it has an earlier term, and terms never fall";
const FEW: &str =
    "too few can have accepted it, or an entry after it, from that entry's own leader";
const OWN_COPY: &str = "its voter's log begins at 0, so that voter made its copy from this log";
const SENDER: &str = "the leader of a committed entry after it had it in its log";
const ELECTION: &str =
    "every voter had stored it when a later leader was elected on validated votes";
const CARRIED: &str =
    "an index is committed that only this entry, or one after it, can have carried";

impl<'a> Beyond<'a> {
    fn of(e: &'a Evidence) -> Beyond<'a> {
        let verdicts = judge(e);
        let read: Vec<&Readable> = e.voters.iter().flatten().collect();
        let mut b = Beyond {
            e,
            read,
            shown: BTreeMap::new(),
        };
        let mut committed: BTreeSet<(u8, u8)> = b
            .read
            .iter()
            .filter(|v| v.base > 0)
            .map(|v| (v.base, v.base_term))
            .collect();
        let entries: Vec<(u8, u8)> = verdicts.entries.iter().map(|x| (x.0, x.1)).collect();
        committed.extend(
            verdicts
                .entries
                .iter()
                .filter(|x| x.2 == Sign::Committed)
                .map(|x| (x.0, x.1)),
        );
        for v in b.read.clone() {
            if let Some((cut, _)) = v.copy
                && v.base == 0
                && let Some(term) = v.term_at(cut)
            {
                b.commit(cut, term, OWN_COPY);
            }
        }
        for &(i, t) in &entries {
            if b.elected_after(i, t) {
                b.commit(i, t, ELECTION);
            }
        }
        for v in b.read.clone() {
            for i in [v.applied(), v.commit] {
                if i > 0 {
                    b.carried(i, v.term_at(i).filter(|_| i == v.commit || i == v.base));
                }
            }
        }
        committed.extend(b.shown.iter().filter(|(_, x)| x.0).map(|(x, _)| *x));
        for &(i, t) in &entries {
            // Its own term's leader had it, and every leader from which a voter accepted it.
            let sent = |u: u8| u == t || b.holding(i, t).any(|h| h.accepted == u);
            if committed.iter().any(|&(j, u)| j >= i && sent(u)) {
                b.commit(i, t, SENDER);
            }
        }
        committed.extend(b.shown.iter().filter(|(_, x)| x.0).map(|(x, _)| *x));
        for &(i, t) in &entries {
            if committed.iter().any(|&(j, u)| j == i && u != t) {
                b.refute(i, t, ANOTHER);
            }
            if b.read.iter().any(|v| v.term_at(i).is_some_and(|u| u > t)) {
                b.refute(i, t, LATER);
            }
            if b.read.iter().any(|v| v.base >= i && v.base_term < t) {
                b.refute(i, t, FALLING);
            }
            if !b.unseen(i) && b.after(i, t).iter().all(|&(j, u)| !b.quorum(j, u)) {
                b.refute(i, t, FEW);
            }
        }
        b
    }

    /// The same of a key: whether it was admitted, and the kind of reasoning that shows it.
    fn of_key(&self, key: Keys) -> Option<(bool, &'static str)> {
        let verdicts = judge(self.e);
        if verdicts.of(key) != Sign::Open {
            return None;
        }
        if one_copy_is_enough(self.e, key) == Sign::NotCommitted {
            return Some((false, ONE_COPY));
        }
        let open = verdicts
            .entries
            .iter()
            .filter(|x| x.2 == Sign::Open && self.e.carries(x.0, x.1, key));
        let shown: Vec<Option<(bool, &'static str)>> =
            open.map(|x| self.shown.get(&(x.0, x.1)).copied()).collect();
        let admitted = shown.iter().flatten().find(|x| x.0);
        let refuted = verdicts.unnamed == Sign::NotCommitted && shown.iter().all(|x| x.is_some());
        admitted
            .or(shown.iter().flatten().next().filter(|_| refuted))
            .copied()
    }

    /// The entries at and before (index, term), in every log that holds it.
    fn before(&self, i: u8, t: u8) -> BTreeSet<(u8, u8)> {
        self.read
            .iter()
            .filter(|v| v.term_at(i) == Some(t))
            .flat_map(|v| (v.base.max(1)..=i).filter_map(|j| Some((j, v.term_at(j)?))))
            .collect()
    }

    /// The entries at and after (index, term), in every log that holds it.
    fn after(&self, i: u8, t: u8) -> BTreeSet<(u8, u8)> {
        self.read
            .iter()
            .filter(|v| v.term_at(i) == Some(t))
            .flat_map(|v| (i..=v.last()).filter_map(|j| Some((j, v.term_at(j)?))))
            .collect()
    }

    fn commit(&mut self, i: u8, t: u8, why: &'static str) {
        for x in self.before(i, t) {
            self.shown.entry(x).or_insert((true, why));
        }
    }

    fn refute(&mut self, i: u8, t: u8, why: &'static str) {
        for x in self.after(i, t) {
            self.shown.entry(x).or_insert((false, why));
        }
    }

    /// Whether a majority can have accepted (index, term) from the leader of its term, and counted
    /// for it: the silent voters, those whose base hides what they accepted, and those that show it.
    fn quorum(&self, i: u8, t: u8) -> bool {
        let can = |v: &Readable| {
            v.rebuilt
                || v.get(i)
                    .map_or(v.base >= i, |h| h.term == t && h.accepted == t)
        };
        let voters = &self.e.voters;
        voters.iter().filter(|v| v.as_ref().is_none_or(can)).count() >= self.e.majority()
    }

    /// Whether a majority can have accepted an entry at or after `index` that no log shows.
    fn unseen(&self, index: u8) -> bool {
        let voters = &self.e.voters;
        voters
            .iter()
            .filter(|v| v.as_ref().is_none_or(|v| v.rebuilt || v.base >= index))
            .count()
            >= self.e.majority()
    }

    /// Index `i` is committed, with an entry of `term` where that is known. Whatever entry carried it
    /// was accepted by a majority from its own leader; what lies before every candidate is committed.
    fn carried(&mut self, i: u8, term: Option<u8>) {
        if self.unseen(i) {
            return;
        }
        let candidates = self
            .read
            .iter()
            .filter(|v| term.is_none_or(|t| v.term_at(i) == Some(t)))
            .flat_map(|v| (i.max(v.base + 1)..=v.last()).filter_map(|j| Some((j, v.term_at(j)?))))
            .filter(|&(j, u)| self.quorum(j, u))
            .map(|(j, u)| self.before(j, u));
        for (j, u) in candidates.reduce(|a, b| &a & &b).unwrap_or_default() {
            self.commit(j, u, CARRIED);
        }
    }

    /// The entry (index, term) as each log that holds it has it.
    fn holding(&self, i: u8, t: u8) -> impl Iterator<Item = &'a Held> {
        let of = move |v: &&'a Readable| v.get(i).filter(|h| h.term == t);
        self.read.iter().filter_map(of)
    }

    /// Whether every voter had stored (index, term), accepted from its own leader, when a leader of a
    /// later term was elected. The votes of a majority were validated, and with them all that those
    /// voters had stored. The one voter that was not read counts where it must have been the later
    /// leader: that one had the entry itself, for a voter accepted it, or one after it, from there.
    fn elected_after(&self, i: u8, t: u8) -> bool {
        let stored = |v: &Readable| v.get(i).is_some_and(|h| h.term == t && h.accepted == t);
        let later = |v: &Readable| v.base_term > t || v.log.iter().any(|h| h.accepted > t);
        let whole: Vec<&Readable> = self.read.iter().filter(|v| !v.rebuilt).copied().collect();
        if !whole.iter().all(|v| stored(v)) {
            return false;
        }
        let sent_by_the_silent_one = || {
            self.read
                .iter()
                .filter(|v| v.term_at(i) == Some(t))
                .flat_map(|v| (i..=v.last()).filter_map(|j| Some((j, v.get(j)?))))
                .filter(|(_, h)| h.term <= t && h.accepted == t + 1)
                .any(|(j, h)| {
                    let had = |x: &Held| x.term == h.term && x.accepted <= t;
                    let can_be = |w: &&Readable| w.base >= j || w.get(j).is_some_and(had);
                    !whole.iter().any(can_be)
                })
        };
        match self.e.silent() {
            0 => whole.iter().any(|v| later(v)),
            1 => sent_by_the_silent_one(),
            _ => false,
        }
    }
}

// ----- the runs ----------------------------------------------------------------------------------

/// At most eight threads: `scripts/check.sh` runs other tests beside this one.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get().min(8))
}

/// For every evidence that some history leads to: what the function says of it, and what was true.
type Truths = HashMap<Evidence, Seen>;

/// Adds to `into` what `from` holds.
fn merge(into: &mut Truths, from: Truths) {
    for (e, seen) in from {
        match into.entry(e) {
            std::collections::hash_map::Entry::Vacant(v) => {
                v.insert(seen);
            }
            std::collections::hash_map::Entry::Occupied(mut o) => {
                for k in 0..2 {
                    o.get_mut().entries[k] |= seen.entries[k];
                    o.get_mut().keys[k] |= seen.keys[k];
                }
            }
        }
    }
}

fn collected(seen: &Collected) -> Truths {
    seen.iter()
        .flat_map(|part| std::mem::take(&mut *part.lock().expect("the evidence")))
        .collect()
}

/// Walks every state of a configuration without a fault. No property may break.
#[track_caller]
fn holds(cfg: &Config, witness: bool) -> Truths {
    let started = Instant::now();
    let model: Group<3> = Group::new(cfg.clone());
    let seen = Arc::clone(&model.seen);
    let checker = model.checker().threads(threads()).spawn_bfs().join();
    assert!(checker.is_done(), "{}: the search ran to its end", cfg.name);
    let discoveries = checker.discoveries();
    for (property, path) in &discoveries {
        assert!(
            property.starts_with("witness"),
            "{}: {property} is broken by\n{}",
            cfg.name,
            narrate(cfg, &path.clone().into_actions(), path.last_state())
        );
    }
    assert!(
        !witness || discoveries.contains_key(W_LATE),
        "{}: {W_LATE} not reached",
        cfg.name
    );
    let truths = collected(&seen);
    eprintln!(
        "{}: {} states, {} kinds of evidence, every property holds ({:.1?})",
        cfg.name,
        checker.unique_state_count(),
        truths.len(),
        started.elapsed()
    );
    truths
}

fn narrate<const N: usize>(cfg: &Config, run: &[Action], last: &State<N>) -> String {
    let mut out = String::new();
    for (k, action) in run.iter().enumerate() {
        writeln!(out, "  {:2}. {action:?}", k + 1).expect("a string");
    }
    let evidence = last.evidence(cfg);
    let truth = last.committed();
    let committed: Vec<String> = (1..=LONGEST as u8)
        .flat_map(|i| (1..=TERMS as u8).map(move |t| (i, t)))
        .filter(|&(i, t)| truth.holds(i, t))
        .map(|(i, t)| format!("{i}.{t}"))
        .collect();
    write!(
        out,
        "  shown:  {} => {}\n  true:   committed [{}], admitted [{}], answered [{}]",
        write_evidence(&evidence),
        write_verdicts(&judge_with(&evidence, cfg.fault)),
        committed.join(" "),
        letters(truth.keys),
        letters(last.answered().keys)
    )
    .expect("a string");
    out
}

// ----- the configurations of the runs ------------------------------------------------------------

/// One term, two places, two entries without a key, nothing else.
const SMALL: Config = Config {
    name: "one term, two entries",
    mechanism_2: false,
    terms: 1,
    longest: 2,
    proposals: 2,
    letters: 0,
    common: 0,
    wipes: 0,
    any_unread: true,
    rebuilds: 0,
    torn: false,
    checkpoints: 0,
    every_step: false,
    fault: None,
};

/// The configurations that every run of this file walks whole.
fn configurations() -> Vec<Config> {
    vec![
        Config {
            name: "one term, three entries, two keys",
            longest: 3,
            proposals: 3,
            letters: 2,
            ..SMALL
        },
        Config {
            name: "one term, three checkpoints",
            checkpoints: 3,
            ..SMALL
        },
        Config {
            name: "two terms, a key",
            terms: 2,
            letters: 1,
            ..SMALL
        },
        Config {
            name: "two terms, one entry with a key, two checkpoints",
            terms: 2,
            proposals: 1,
            letters: 1,
            checkpoints: 2,
            ..SMALL
        },
        Config {
            name: "two terms after a common entry, a checkpoint",
            terms: 2,
            common: 1,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "two terms, one entry with a key, a voter rebuilt",
            terms: 2,
            proposals: 1,
            letters: 1,
            rebuilds: 1,
            ..SMALL
        },
        Config {
            name: "three terms, one place, two entries",
            terms: 3,
            longest: 1,
            ..SMALL
        },
        Config {
            name: "three terms, one entry with a key",
            terms: 3,
            proposals: 1,
            letters: 1,
            ..SMALL
        },
        Config {
            name: "mechanism 2: two terms, two keys, a voter rebuilt",
            mechanism_2: true,
            terms: 2,
            letters: 2,
            rebuilds: 1,
            ..SMALL
        },
        Config {
            name: "mechanism 2: two terms, a key, a checkpoint",
            mechanism_2: true,
            terms: 2,
            letters: 1,
            checkpoints: 1,
            ..SMALL
        },
    ]
}

/// The configurations in which a voter's own copy tells of a key that it lacks (finding 52): a deposed
/// leader's entry with the key, another entry committed at its index or after it, and checkpoints. They
/// stand apart, for the file's cases are drawn from the list above.
fn with_copies() -> Vec<Config> {
    vec![
        Config {
            name: "copies: one place, two entries, two keys, three checkpoints",
            terms: 2,
            longest: 1,
            letters: 2,
            checkpoints: 3,
            ..SMALL
        },
        Config {
            name: "copies: one place, two entries, a key, a voter rebuilt, its copy damaged",
            terms: 2,
            longest: 1,
            letters: 1,
            rebuilds: 1,
            torn: true,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "copies: two entries with a key after a common one, a checkpoint",
            terms: 2,
            common: 1,
            letters: 1,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "copies, mechanism 2: three entries in two places, a key, a checkpoint",
            mechanism_2: true,
            terms: 2,
            proposals: 3,
            letters: 1,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "copies, mechanism 2: one place, a key, a voter rebuilt, its copy damaged",
            mechanism_2: true,
            terms: 2,
            longest: 1,
            letters: 1,
            rebuilds: 1,
            torn: true,
            checkpoints: 2,
            ..SMALL
        },
    ]
}

/// Larger bounds, for a run by hand.
fn larger() -> Vec<Config> {
    vec![
        Config {
            name: "two terms, two entries, a voter rebuilt",
            terms: 2,
            rebuilds: 1,
            ..SMALL
        },
        Config {
            name: "two terms, two entries, a checkpoint",
            terms: 2,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "two terms, three entries",
            terms: 2,
            longest: 3,
            proposals: 3,
            ..SMALL
        },
        Config {
            name: "three terms, two entries",
            terms: 3,
            ..SMALL
        },
        Config {
            name: "two terms, three entries in two places, a checkpoint",
            terms: 2,
            proposals: 3,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "three terms, one entry with a key, a voter rebuilt",
            terms: 3,
            proposals: 1,
            letters: 1,
            rebuilds: 1,
            ..SMALL
        },
        Config {
            name: "copies, mechanism 2: three entries in two places, a key, two checkpoints",
            mechanism_2: true,
            terms: 2,
            proposals: 3,
            letters: 1,
            checkpoints: 2,
            ..SMALL
        },
        Config {
            name: "copies, mechanism 2: after a common entry, a voter rebuilt, its copy damaged",
            mechanism_2: true,
            terms: 2,
            common: 1,
            letters: 1,
            rebuilds: 1,
            torn: true,
            checkpoints: 1,
            ..SMALL
        },
    ]
}

// ----- how tight the verdicts are (V4) -----------------------------------------------------------

/// The kinds of reasoning that fail in a group where a voter has been rebuilt. It accepts again, from
/// the present leader, what it had accepted from an earlier one, so its log no longer shows that it
/// was of the majority; and nothing in the evidence says that a rebuild has ended.
const WITHOUT_REBUILDS: [&str; 2] = [FEW, CARRIED];

/// For each kind of reasoning, or none: the open verdicts of which every history agrees, the
/// shortest example, and the verdicts of which the reasoning would be wrong.
type Kinds = BTreeMap<&'static str, (usize, String, usize)>;

const NONE: &str = "for no reason that this file knows: the bounds may be too narrow";
const ONE_COPY: &str =
    "one voter's copy at or past its entry lacks it: enough by logic, and not by the count";

/// (V4) of the entries, or of the keys, of a set of evidence.
#[derive(Default)]
struct Tight {
    open: usize,
    /// The open ones of which every history that leads to their evidence agrees, by kind.
    kinds: Kinds,
    /// Of the keys: those that the voters' own copies alone show as not admitted, which were open
    /// before finding 52, and the shortest example.
    gone: (usize, String),
}

impl Tight {
    /// Notes one verdict: its sign, the truths of the histories that lead to the evidence, and what
    /// reasoning beyond the verdict's says of it.
    fn note(
        &mut self,
        sign: Sign,
        histories: [bool; 2],
        why: Option<(bool, &'static str)>,
        example: impl Fn(&str) -> String,
    ) {
        if let Some((committed, why)) = why
            && histories[usize::from(!committed)]
        {
            self.kinds.entry(why).or_default().2 += 1;
        }
        self.open += usize::from(sign == Sign::Open);
        if sign == Sign::Open && histories != [true, true] {
            let kind = self.kinds.entry(why.map_or(NONE, |w| w.1)).or_default();
            kind.0 += 1;
            shorter(
                &mut kind.1,
                example(if histories[1] { "" } else { "never " }),
            );
        }
    }

    fn print(&self, what: &str) {
        let all: usize = self.kinds.values().map(|k| k.0).sum();
        eprintln!(
            "  {} {what} open; of {all} every history agrees:",
            self.open
        );
        for (why, (count, example, wrong)) in &self.kinds {
            if *count > 0 {
                eprintln!("  {count:6}  {why}\n          {example}");
            }
            if *wrong > 0 {
                eprintln!("          (as a rule it would be wrong of {wrong} {what}: {why})");
            }
        }
    }
}

fn shorter(have: &mut String, other: String) {
    if have.is_empty() || (other.len(), &other) < (have.len(), have) {
        *have = other;
    }
}

/// (V4): the open verdicts of `truths` of which every history that leads to their evidence agrees, of
/// the entries and of the keys.
fn agreed(truths: &Truths) -> [Tight; 2] {
    let [mut entries, mut keys] = [Tight::default(), Tight::default()];
    for (e, seen) in truths {
        let beyond = Beyond::of(e);
        for (k, &(i, t, sign)) in seen.verdicts.entries.iter().enumerate() {
            let histories = seen.entries.map(|of| of & 1 << k != 0);
            let why = beyond.shown.get(&(i, t)).copied();
            entries.note(sign, histories, why, |never| {
                format!("{}   ({i}.{t} is {never}committed)", write_case(e))
            });
        }
        for (k, &(key, sign)) in seen.verdicts.keys.iter().enumerate() {
            let histories = seen.keys.map(|of| of & 1 << k != 0);
            keys.note(sign, histories, beyond.of_key(key), |never| {
                format!("{}   ({} is {never}admitted)", write_case(e), letters(key))
            });
            if seen.verdicts.by_copies & key != 0 {
                keys.gone.0 += 1;
                shorter(&mut keys.gone.1, write_case(e));
            }
        }
    }
    [entries, keys]
}

fn print_agreed(name: &str, truths: &Truths) {
    let [entries, keys] = agreed(truths);
    eprintln!("(V4) {name}: {} kinds of evidence", truths.len());
    entries.print("entries");
    let (gone, example) = &keys.gone;
    eprintln!(
        "  {gone} keys not admitted by the voters' own copies, open without them (finding 52)"
    );
    if *gone > 0 {
        eprintln!("          {example}");
    }
    keys.print("keys");
}

/// (V1) to (V3), the two properties of the model itself, and (V4)'s collection, over one list.
fn walk(configurations: Vec<Config>) -> [Truths; 2] {
    let mut all = [Truths::new(), Truths::new()];
    for cfg in configurations {
        let truths = holds(&cfg, false);
        for (why, (_, _, wrong)) in agreed(&truths).into_iter().flat_map(|of| of.kinds) {
            assert!(
                wrong == 0 || cfg.rebuilds > 0 && WITHOUT_REBUILDS.contains(&why),
                "{}: {why}: wrong of {wrong} verdicts",
                cfg.name
            );
        }
        merge(&mut all[usize::from(cfg.mechanism_2)], truths);
    }
    print_agreed("mechanisms 1 and 3", &all[0]);
    print_agreed("mechanism 2", &all[1]);
    all
}

/// Every state after the fence of every configuration, with every set of voters unread: (V1), (V2)
/// and (V3) hold. Then (V4): the open verdicts of which every history agrees, printed by kind. And the
/// two histories of §7.6 L2717 are both among the model's: one evidence, both truths, no answer.
#[test]
fn every_verdict_is_true() {
    let [truths, _] = walk(configurations());
    let mut e = read_evidence("m3 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0::-:0:-").expect("L2717");
    e.voters.sort_unstable();
    let seen = &truths[&e];
    assert_eq!((seen.entries, seen.keys), ([1, 1], [1, 1]), "L2717");
    assert_eq!(seen.verdicts.entries, [(1, 1, Sign::Open)], "L2717");
    assert_eq!(seen.verdicts.keys, [(1, Sign::Open)], "L2717");
}

/// The same where a voter's own copy tells of a key that it lacks (finding 52), and then the comparison
/// with the rule that one copy is enough, over every evidence of these configurations: one voter's
/// copy is altered, so that a key is gone that it held.
#[test]
fn the_copies_tell_of_a_key() {
    for truths in walk(with_copies()) {
        let proved = |seen: &Seen| seen.verdicts.by_copies != 0;
        assert!(truths.values().any(proved), "the copies show something");
        let altered = Altered::of(&truths);
        altered.print();
        assert!(
            altered.by_one_copy.0 > 0,
            "one altered copy outweighs two logs"
        );
        assert_eq!(altered.by_count.0, 0, "{}", altered.by_count.1);
    }
}

/// One altered disk against two others: every history that leaves the first evidence has admitted the
/// key. With the key gone from one copy, the rule that one copy is enough proves that it never was; the
/// count leaves it open, and where the evidence shows its entry committed, recovers it.
#[test]
fn one_copy_is_not_enough() {
    for (left, altered, by_count) in [
        (
            "m3 0.0:1/1a:-:0:1a 0.0:1/1a:-:0:- 0.0:1/1a:-:0:-",
            "m3 0.0:1/1a:-:0:1 0.0:1/1a:-:0:- 0.0:1/1a:-:0:-",
            Sign::Open,
        ),
        (
            "m3 0.0:1/1a:-:0:1a 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:-",
            "m3 0.0:1/1a:-:0:1 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:-",
            Sign::Committed,
        ),
    ] {
        let [left, altered] = [left, altered].map(|e| read_evidence(e).expect("a case"));
        assert_eq!(judge(&left).of(1), Sign::Committed);
        assert_eq!(judge(&altered).of(1), by_count);
        let by_one_copy = one_copy_is_enough(&altered, 1);
        let expected = match by_count {
            Sign::Open => Sign::NotCommitted,
            sign => sign,
        };
        assert_eq!(by_one_copy, expected);
    }
}

/// What one altered copy does to the verdict on a key that is committed, under both rules.
#[derive(Default)]
struct Altered {
    /// Every evidence with a whole copy that holds a key, and that copy without the key.
    tried: usize,
    refused: usize,
    /// Proofs of non-admission, all of them false: by the rule that one copy is enough, and by the
    /// count; where as many other voters as a majority hold the key's entry in their logs, or may hold it
    /// since they were not read or are not whole. With the shortest example, of the first rule's where
    /// every voter is read and whole. Then how many there are where fewer do.
    by_one_copy: (usize, String),
    by_count: (usize, String),
    fewer: [usize; 2],
    /// Of the count's, those that finding 52 adds: the others stood before it.
    added: usize,
}

impl Altered {
    fn of(truths: &Truths) -> Altered {
        let mut found = Altered::default();
        for e in truths.keys() {
            for (v, read) in e.voters.iter().enumerate() {
                let Some(Readable {
                    rebuilt: false,
                    copy: Some((cut, table)),
                    ..
                }) = read
                else {
                    continue;
                };
                for key in (0..26).map(|k| 1 << k).filter(|k| table & k != 0) {
                    let mut other = e.clone();
                    if let Some(read) = &mut other.voters[v] {
                        read.copy = Some((*cut, table & !key));
                    }
                    found.add(&other, v, key);
                }
            }
        }
        found
    }

    fn add(&mut self, e: &Evidence, altered: usize, key: Keys) {
        self.tried += 1;
        let verdicts = judge(e);
        if verdicts.refused {
            self.refused += 1;
            return;
        }
        let holds = |v: &Option<Readable>, i: u8, t: u8| {
            v.as_ref()
                .is_none_or(|v| v.rebuilt || v.get(i).is_some_and(|h| h.term == t))
        };
        let others = |i: u8, t: u8| {
            let others = e.voters.iter().enumerate().filter(|(v, _)| *v != altered);
            others.filter(|(_, v)| holds(v, i, t)).count()
        };
        let entries = verdicts.entries.iter();
        let enough = entries
            .filter(|x| x.2 != Sign::NotCommitted && e.carries(x.0, x.1, key))
            .any(|x| others(x.0, x.1) >= e.majority());
        let signs = [one_copy_is_enough(e, key), verdicts.of(key)];
        let found = [&mut self.by_one_copy, &mut self.by_count];
        for (k, (sign, found)) in signs.into_iter().zip(found).enumerate() {
            if sign != Sign::NotCommitted {
                continue;
            }
            if enough {
                found.0 += 1;
                if k == 1 || e.silent() == 0 {
                    shorter(&mut found.1, write_case(e));
                }
            } else {
                self.fewer[k] += 1;
            }
        }
        self.added += usize::from(verdicts.by_copies & key != 0);
    }

    fn print(&self) {
        eprintln!(
            "one copy altered, so that a committed key is gone: {} times, {} refused\n  \
             a majority of others hold its entry, or may: one copy is enough, {} false proofs; the \
             count, {}\n  fewer do: one copy is enough, {}; the count, {}, of which finding 52 adds {}\n    {}",
            self.tried,
            self.refused,
            self.by_one_copy.0,
            self.by_count.0,
            self.fewer[0],
            self.fewer[1],
            self.added,
            self.by_one_copy.1
        );
    }
}

/// The same with larger bounds: `cargo test -p mt-conformance --test tessera_verdict_model --
/// --include-ignored --nocapture`.
#[test]
#[ignore = "minutes; run by hand"]
fn every_verdict_is_true_with_larger_bounds() {
    let mut all = configurations();
    all.extend(larger());
    walk(all);
}

/// The model with every step of its own, wipes, restarts and steps after the fence among them, leads
/// to the same evidence with the same truths as the model with the short cuts, which the larger
/// configurations use.
#[test]
fn the_short_cuts_lose_nothing() {
    let small = [
        Config {
            name: "one term, two entries",
            ..SMALL
        },
        Config {
            name: "one term, an entry with a key, a checkpoint",
            longest: 1,
            proposals: 1,
            letters: 1,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "two terms, one entry with a key",
            terms: 2,
            longest: 1,
            proposals: 1,
            letters: 1,
            ..SMALL
        },
        Config {
            name: "one term, an entry with a key, a voter rebuilt",
            longest: 1,
            proposals: 1,
            letters: 1,
            rebuilds: 1,
            ..SMALL
        },
        Config {
            name: "one term, an entry with a key, a checkpoint, its voter rebuilt, its copy damaged",
            longest: 1,
            proposals: 1,
            letters: 1,
            rebuilds: 1,
            torn: true,
            checkpoints: 1,
            ..SMALL
        },
        Config {
            name: "mechanism 2: two terms, two entries",
            mechanism_2: true,
            terms: 2,
            ..SMALL
        },
    ];
    for short in small {
        let every = Config {
            wipes: 3,
            any_unread: false,
            every_step: true,
            ..short.clone()
        };
        lead_to_the_same(&short, &every);
    }
}

#[track_caller]
fn lead_to_the_same(short: &Config, every: &Config) {
    let found = holds(short, false);
    let expected = holds(every, !short.mechanism_2);
    for (e, seen) in &found {
        let other = expected.get(e);
        assert!(
            other.is_some_and(|o| o.entries == seen.entries && o.keys == seen.keys),
            "{}: {}\nwith every step: {:?}, with the short cuts: {:?} {:?}",
            short.name,
            write_case(e),
            other.map(|o| (o.entries, o.keys)),
            seen.entries,
            seen.keys
        );
    }
    let missing = expected.keys().find(|e| !found.contains_key(e));
    assert!(
        missing.is_none(),
        "{}: the short cuts do not reach {}",
        short.name,
        missing.map(write_case).unwrap_or_default()
    );
}

/// The same for two terms and two entries, with every set of voters unread in place of the wipes.
#[test]
#[ignore = "minutes; run by hand"]
fn the_short_cuts_lose_nothing_with_two_entries() {
    let short = Config {
        name: "two terms, two entries",
        terms: 2,
        ..SMALL
    };
    let every = Config {
        every_step: true,
        ..short.clone()
    };
    lead_to_the_same(&short, &every);
}

// ----- the faults --------------------------------------------------------------------------------

/// Searches breadth first until each property is broken, and prints a shortest run to it. (The
/// checker of `stateright` shares its work out in blocks, with one thread as well, so the runs that it
/// finds are not the shortest.)
#[track_caller]
fn finds(cfg: Config, properties: &[&'static str]) {
    let started = Instant::now();
    let model = Group::<3>::new(cfg.clone());
    let fault = cfg.fault.expect("a fault");
    let start = model.init_states()[0];
    let mut known = HashSet::from([hash_of(&start)]);
    // Each state's predecessor in `came`, and the step from it.
    let mut came: Vec<Option<(usize, Action)>> = vec![None];
    let mut queue = VecDeque::from([(0, start)]);
    let mut wanted: Vec<&Property<Group<3>>> = Vec::new();
    let all = model.properties();
    wanted.extend(all.iter().filter(|p| properties.contains(&p.name)));
    let mut actions = Vec::new();
    while let Some((at, s)) = queue.pop_front() {
        wanted.retain(|property| {
            if (property.condition)(&model, &s) {
                return true;
            }
            let mut run = Vec::new();
            let mut back = at;
            while let Some((before, action)) = came[back] {
                run.push(action);
                back = before;
            }
            run.reverse();
            eprintln!(
                "{fault:?} breaks {}:\n{}",
                property.name,
                narrate(&cfg, &run, &s)
            );
            false
        });
        if wanted.is_empty() {
            break;
        }
        actions.clear();
        model.actions(&s, &mut actions);
        for &action in &actions {
            if let Some(next) = model.next_state(&s, action)
                && known.insert(hash_of(&next))
            {
                came.push(Some((at, action)));
                queue.push_back((came.len() - 1, next));
            }
        }
    }
    assert!(
        wanted.is_empty(),
        "{fault:?} must break {:?} ({} states)",
        wanted.iter().map(|p| p.name).collect::<Vec<_>>(),
        came.len()
    );
    eprintln!(
        "{fault:?}: {} states ({:.1?})\n",
        came.len(),
        started.elapsed()
    );
}

/// One entry with a key, every step of its own.
const FAULTY: Config = Config {
    longest: 1,
    proposals: 1,
    letters: 1,
    any_unread: false,
    every_step: true,
    ..SMALL
};

/// Every fault of §7.8 (L2992 to L2997) and of §7.6 (L2736, L2740) that concerns what a recovered log
/// shows is found.
#[test]
fn every_fault_is_found() {
    let with = |fault| Config {
        fault: Some(fault),
        ..FAULTY
    };
    finds(with(Fault::RecordBeforeValidation), &[V1_, QUORUM]);
    finds(with(Fault::CheckBeforeWrite), &[QUORUM, V1_]);
    finds(with(Fault::ReportFailedWrite), &[QUORUM, V1_]);
    finds(with(Fault::BytesAreCommitted), &[V1_]);
    finds(with(Fault::UnrecordedNeverCounted), &[V2_, V3_]);
    finds(
        Config {
            terms: 2,
            ..with(Fault::EarlierTermByCount)
        },
        &[V1_],
    );
    finds(
        Config {
            wipes: 1,
            ..with(Fault::WipedIsEmpty)
        },
        &[V2_, V3_],
    );
    finds(with(Fault::EarlyCopyIsRead), &[V2_, V3_]);
}

/// What the verdicts rest on besides, each shown by what falls without it: that the evidence says
/// which voter was rebuilt; that a copy's cut says nothing of its voter's own log, neither that it is
/// committed nor that it is not; that what a copy lacks shows nothing where its voter is not whole yet,
/// nor of an entry after its cut (finding 52); and that a voter compares a candidate's log with all that
/// it stores, validated or not (Raft's election restriction), without which the majority of L1698 does not
/// commit. The first of finding 52's two needs a damaged copy, whose cut says more than its table holds: a
/// whole copy of a voter in a rebuild tells the truth, as any other does.
#[test]
fn what_the_verdicts_rest_on() {
    let with = |fault| Config {
        fault: Some(fault),
        ..FAULTY
    };
    finds(
        Config {
            rebuilds: 1,
            ..with(Fault::RebuiltIsIntact)
        },
        &[V2_, V3_],
    );
    finds(
        Config {
            terms: 2,
            longest: 2,
            proposals: 2,
            letters: 0,
            common: 1,
            checkpoints: 1,
            every_step: false,
            ..with(Fault::CutCoversOwnLog)
        },
        &[V1_],
    );
    finds(
        Config {
            longest: 2,
            proposals: 2,
            checkpoints: 1,
            any_unread: true,
            every_step: false,
            ..with(Fault::CutRefutes)
        },
        &[V2_],
    );
    finds(
        Config {
            rebuilds: 1,
            torn: true,
            checkpoints: 1,
            ..with(Fault::RebuiltCopyLacks)
        },
        &[V2_, V3_],
    );
    finds(
        Config {
            longest: 2,
            common: 1,
            checkpoints: 1,
            ..with(Fault::EarlierCutLacks)
        },
        &[V2_, V3_],
    );
    finds(
        Config {
            terms: 2,
            proposals: 2,
            letters: 2,
            ..with(Fault::VoteByEligible)
        },
        &[ONE],
    );
}

// ----- five voters, by chance --------------------------------------------------------------------

/// A sequence of numbers that is the same in every run (splitmix64).
struct Chance(u64);

impl Chance {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}

const FIVE: Config = Config {
    name: "five voters",
    terms: 3,
    longest: 3,
    proposals: 5,
    letters: 4,
    rebuilds: 1,
    checkpoints: 2,
    ..SMALL
};

/// `walks` runs of a group of five, each of as many steps as chance gives it: what its voters show at
/// the end, with at most two of them unread. The fence is tried at every state on the way, with every
/// set of voters unread.
fn five_voters(cfg: &Config, walks: usize) -> (Vec<Evidence>, Truths) {
    let model: Group<5> = Group::new(cfg.clone());
    let mut chance = Chance(if cfg.mechanism_2 { 2 } else { 3 });
    let mut found = Vec::new();
    for _ in 0..walks {
        let mut s = model.init_states()[0];
        let mut run = Vec::new();
        for _ in 0..10 + chance.below(70) {
            let fenced = model.next_state(&s, Action::Fence).expect("the fence");
            for property in model.properties() {
                assert!(
                    property.name.starts_with("witness") || (property.condition)(&model, &fenced),
                    "{} is broken by\n{}",
                    property.name,
                    narrate(cfg, &run, &fenced)
                );
            }
            let mut actions = Vec::new();
            model.actions(&s, &mut actions);
            let action = actions[chance.below(actions.len())];
            if action == Action::Fence {
                continue;
            }
            if let Some(next) = model.next_state(&s, action) {
                run.push(action);
                s = next;
            }
        }
        let mut e = s.evidence(cfg);
        for _ in 0..chance.below(3) {
            e.voters[chance.below(5)] = None;
        }
        found.push(e);
    }
    (found, collected(&model.seen))
}

#[test]
fn five_voters_by_chance() {
    for (mechanism_2, torn) in [(false, false), (true, false), (false, true), (true, true)] {
        let started = Instant::now();
        let cfg = Config {
            mechanism_2,
            torn,
            ..FIVE
        };
        let (found, truths) = five_voters(&cfg, 4_000);
        let different: BTreeSet<&Evidence> = found.iter().collect();
        let by_copies = truths
            .values()
            .filter(|seen| seen.verdicts.by_copies != 0)
            .count();
        eprintln!(
            "five voters, mechanism 2 {mechanism_2}, copies damaged {torn}: {} runs, {} ends, {} \
             kinds of evidence, {by_copies} where copies alone show a key as not admitted, every \
             property holds ({:.1?})",
            found.len(),
            different.len(),
            truths.len(),
            started.elapsed()
        );
        assert!(by_copies > 0, "the copies show something");
        let altered = Altered::of(&truths);
        altered.print();
        assert_eq!(altered.by_count.0, 0, "{}", altered.by_count.1);
    }
}

// ----- the file of cases -------------------------------------------------------------------------

/// The cases of §7.6, then those of the form's own rules, each with its verdict written by hand.
const NAMED: &str = "\
# The gate's cases (TESSERA_foundation_specification.md, §7.6; L2710 is its line 2710).
#
# L2710, L2711: a voter's write reached its disk after the fence, or it stopped before it validated.
# Its bytes make a majority with the leader's, and nothing shows them eligible.
m3 0.0:1/1a:1.1:0:- 0.0:1/1a:-:0:- 0.0::-:0:- => c0 1.1? | a?
# L2712: the leader's own write stalled in the same way.
m3 0.0:1/1a:-:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:- => c0 1.1? | a?
# L2713: a majority had validated; the leader learned of it after the fence, or never.
m3 0.0:1/1a:1.1:1:- 0.0:1/1a:1.1:0:- 0.0::-:0:- => c1 1.1+ | a+
m3 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:- => c1 1.1+ | a+
# L2714, L2717: a majority validated and stopped before any record was durable, or one of them never
# validated: the same bytes, and one answer for both histories.
m3 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0::-:0:- => c0 1.1? | a?
m3 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- => c0 1.1? | a?
# L2715: the record of eligibility was stalled until after the fence, and is true.
m3 0.0::-:0:- 0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:- => c1 1.1+ | a+
# L2718: one voter's commit position covers the entry; then records of eligibility at a majority.
m3 0.0:1/1a:-:1:- 0.0:1/1a:-:0:- 0.0::-:0:- => c1 1.1+ | a+
m3 0.0:1/1a:1.1:0:- 0.0::-:0:- 0.0:1/1a:1.1:0:- => c1 1.1+ | a+
# L2719: Figure 8 of the Raft paper. The entry of term 1 is eligible at a majority, accepted at one of
# them from the leader of term 3. Then the entry of term 3 is at a majority as well.
m3 0.0:1/1a,3/3b:2.3:0:- 0.0:1/3a:1.1:0:- 0.0:2/2c:1.2:0:- => c0 1.1? 1.2- 2.3- | a? b- c-
m3 0.0:1/1a,3/3b:2.3:0:- 0.0:1/3a,3/3b:2.3:0:- 0.0:2/2c:1.2:0:- => c2 1.1+ 1.2- 2.3+ | a+ b+ c-
# L2720, a joint configuration, has no form here.
# L2721: at a minority of intact voters; then with one of the others unreadable.
m3 0.0:1/1a:1.1:0:- 0.0::-:0:- 0.0::-:0:- => c0 1.1- | a-
m3 0.0:1/1a:1.1:0:- - 0.0::-:0:- => c0 1.1? | a?
# L2734: fenced and readable. Key a was admitted after the backup's cut at 2.
m3 2.1:1/1a:3.1:3:2 2.1:1/1a:3.1:2:2 2.1::2.1:2:2 => c3 3.1+ | a+
# L2736, L2737: a copy taken too early, or a voter reconfigured in place, is a voter not read.
m3 0.0:1/1a:-:0:- - 0.0:1/1a:-:0:- => c0 1.1? | a?
m3 - 0.0::-:0:- 0.0:1/1a:1.1:0:- => c0 1.1? | a?
# L2738: a fenced voter ran on and wrote an entry of a later term, which it could not validate.
m3 0.0:1/1a,2/2b:1.1:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:- => c1 1.1+ 2.2- | a+ b-
# L2739: a majority wiped. Nothing is proved not admitted; what one voter shows committed is recovered.
m3 - - 0.0:1/1a:1.1:0:- => c0 1.1? | a?
m3 - - 0.0:1/1a,1/1b:2.1:1:- => c1 1.1+ 2.1? | a+ b?
m3 - - 0.0::-:0:- => c0 |
# L2740: wiped is not empty. The voters that held the entry are gone, or one of them is.
m3 - 0.0::-:0:- - => c0 |
m3 - 0.0:1/1a:-:0:- 0.0::-:0:- => c0 1.1? | a?
# L2742: the body given up: every voter counts as not retained.
m3 - - - => c0 |
#
# The rules of this form.
#
# A record of eligibility whose term is not that of the entry at its index covers nothing; nor does one
# past the log's end; one below the base covers nothing above it.
m3 0.0:2/2a:1.1:0:- 0.0:2/2a:1.2:0:- 0.0::-:0:- => c0 1.2? | a?
m3 0.0:1/1a:2.1:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:- => c0 1.1? | a?
m3 2.1:1/1a:1.1:0:2 2.1:1/1a:3.1:0:2 2.1::-:0:2 => c2 3.1? | a?
# A record covers what lies before its index; each entry counts by its own term of acceptance.
m3 0.0:1/1a,1/1b:2.1:0:- 0.0:1/1a,1/1b:1.1:0:- 0.0::-:0:- => c1 1.1+ 2.1? | a+ b?
m3 0.0:1/1a,1/1b:2.1:0:- 0.0:1/1a,1/2b:2.1:0:- 0.0::-:0:- => c1 1.1+ 2.1? | a+ b?
# Two logs that hold an entry of one index and term are the same through it.
m3 0.0:1/1a,2/2b:-:2:- 0.0:1/2a,2/2b:-:0:- 0.0:2/2c:-:0:- => c2 1.1+ 1.2- 2.2+ | a+ b+ c-
m3 2.2::2.2:0:2ab 0.0:1/1a,2/2b,2/2c:-:0:- 0.0:1/1a:-:0:- => c2 1.1+ 2.2+ 3.2- | a+ b+ c-
# An entry beside one of another term that is shown committed at its index is not committed, whatever
# the count (finding 45). Its key may still be open: too many voters are not read, or another entry
# carries it (L1772).
m3 0.0:2/2a:1.2:1:- 0.0:1/1b:1.1:0:- - => c1 1.1- 1.2+ | a+ b-
m3 0.0:2/2a:1.2:1:- 0.0:1/1b:1.1:0:- - - - => c1 1.1- 1.2+ | a+ b?
m3 0.0:2/2a:1.2:1:- 0.0:1/1b:1.1:0:- 0.0:2/2a,3/3b:-:0:- - - => c1 1.1- 1.2+ 2.3? | a+ b?
m3 0.0:2/2a:1.2:1:- 0.0:1/1b:1.1:0:- 0.0:2/2a:-:0:- => c1 1.1- 1.2+ | a+ b-
# A base past an index whose entry nothing shows: its voter may hold any entry of that index, so the
# entry stays open. Its key does not where the voter's copy lacks it (finding 52, below).
m3 2.1::2.1:0:2a 0.0:1/1a:1.1:0:- 2.1::-:0:2a => c2 1.1? | a+
m3 2.1::2.1:0:2a 0.0:1/1b:1.1:0:- 2.1::-:0:2a => c2 1.1? | a+ b-
m3 2.2::2.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2::-:0:2a => c2 1.1? 2.1- | a+ b- c-
# Another entry carries the same key after the cut, of which those copies tell nothing: the key follows
# it too (L1772). Shown not committed, both are; held by two without a record, it is open, and so is the
# key; shown committed, the key completed.
m3 2.2:2/2b:3.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2::-:0:2a => c2 1.1? 2.1- 3.2- | a+ b- c-
m3 2.2:2/2b:3.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2:2/2b:-:0:2a => c2 1.1? 2.1- 3.2? | a+ b? c-
m3 2.2:2/2b:3.2:0:2a 0.0:1/1b,1/1c:2.1:0:- 2.2:2/2b:3.2:0:2a => c3 1.1? 2.1- 3.2+ | a+ b+ c-
# A key whose completion a copy's table holds is recovered, although no log has its entry.
m3 1.1::1.1:1:1a - - => c1 | a+
# A copy's cut shows an index committed, and nothing of its voter's own log, for another voter may have
# made the copy: the cut lies past the log's end, or past a stale entry.
m3 0.0:1/1a:1.1:0:2ab 0.0:1/1a:-:0:- 0.0:1/1a,1/1b:-:0:- => c2 1.1? 2.1? | a+ b+
m3 0.0::-:0:2a 0.0:1/1b:1.1:0:- 2.1::-:0:2a => c2 1.1? | a+ b-
m3 0.0::-:0:2a 0.0:1/1b,1/1c:1.1:0:- 0.0:1/1b:1.1:0:- => c2 1.1+ 2.1? | a+ b+ c-
m3 1.1::1.1:1:3ab 0.0:1/1a:-:0:- - => c3 1.1+ | a+ b+
m3 1.1:1/1b:2.1:1:2a 1.1:2/2a:2.2:0:1 - => c2 2.1? 2.2? | a+ b?
# The same, and the entry at the cut is shown to be another: the stale one is not committed, and
# neither is what follows it in its log (finding 45). What stands at the same index in a log that does
# not hold the stale entry stays open.
m3 0.0:2/2a,2/2d:-:1:- 0.0:1/1b,1/1c:-:0:- - => c1 1.1- 1.2+ 2.1- 2.2? | a+ b- c- d?
m3 1.1:1/1b:2.1:1:2a 1.1:2/2a:2.2:2:1 - => c2 2.1- 2.2+ | a+ b-
m3 1.1:1/1b,1/1c:3.1:1:2a 1.1:2/2a:2.2:2:1 - => c2 2.1- 2.2+ 3.1- | a+ b- c-
# Evidence that contradicts itself is refused whole: two entries committed at one index, by themselves or
# through one that follows (finding 47); two entries of
# one index and term; a commit that too few of the voters hold for a majority ever to have held it, as a
# copy taken too early or a disk set back leaves it (L2736). With a voter unread it is no contradiction.
m3 0.0:1/1a:-:1:- 0.0:2/2b:-:1:- - => refused
m3 0.0:2/2a:-:1:- 0.0:1/1b,3/3c:-:2:- - => refused
m3 0.0:2/2a,2/2b:-:1:- 2.1::2.1:0:2c - => refused
m3 2.1::-:0:2a 0.0:1/1a,2/2b:-:2:- - => refused
m3 0.0:1/1a:-:0:- 0.0:1/1b:-:0:- - => refused
m3 0.0:1/1a:-:0:- 0.0:1/1_:-:0:- - => refused
m3 0.0:1/1a:-:1:- 0.0::-:0:- 0.0::-:0:- => refused
m3 0.0:1/1a:-:1:- 0.0::-:0:- - => c1 1.1+ | a+
m3 0.0:1/1a:-:1:- 0.0::-:0:- r0.0::-:0:- => c1 1.1+ | a+
m3 1.1::-:0:1a 0.0::-:0:- 0.0::-:0:- => refused
m3 0.0::-:0:2a 0.0:1/1b:1.1:0:- 0.0::-:0:- => refused
m2 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0:2/2b:-:1:- => refused
# A rebuilt voter: what it holds counts, that it lacks an entry does not.
m3 r0.0::-:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:- => c0 1.1? | a?
m3 r0.0:1/1a:1.1:0:- 0.0:1/1a:1.1:0:- 0.0::-:0:- => c1 1.1+ | a+
m3 r0.0:1/1a:-:0:- 0.0::-:0:- 0.0::-:0:- => c0 1.1- | a-
m3 r0.0::-:0:- r0.0::-:0:- 0.0:1/1a:-:1:- => c1 1.1+ | a+
m3 r1.1::-:0:1a - 0.0:1/1a,1/1b:2.1:0:- => c1 1.1+ 2.1? | a+ b?
# Mechanism 2: a stored write is a valid write. The term of acceptance still decides.
m2 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- 0.0::-:0:- => c1 1.1+ | a+
m2 0.0:1/1a:-:0:- 0.0:1/2a:-:0:- 0.0::-:0:- => c0 1.1? | a?
m2 0.0:1/1a:-:0:- - 0.0::-:0:- => c0 1.1? | a?
m2 0.0:1/1a:-:0:- 0.0::-:0:- 0.0::-:0:- => c0 1.1- | a-
#
# What the voters' own copies show of a key (finding 52). A voter does not hold, in its applied state, an
# entry whose key its copy lacks, where the copy's cut is at or after the entry. Each copy speaks for its
# own voter, and the count of L1770 decides. The sign of the entry itself stays as it is without this.
#
# A deposed leader's entry stands in its own log alone. The two other voters have their cuts at its
# index, then after it.
m3 0.0:1/1a:1.1:0:- 0.0:2/2_:-:0:1 0.0:2/2_:-:0:1 => c1 1.1? 1.2? | a-
m3 0.0:1/1a:1.1:0:- 2.2::-:0:2 2.2::2.2:0:2 => c2 1.1? | a-
# The same under mechanism 2.
m2 0.0:1/1a:-:0:- 2.2::-:0:2 2.2::-:0:2 => c2 1.1? | a-
# One copy is enough where the log of the third voter shows that it does not hold the entry; with that
# voter unread it is not, for an unread voter may hold it.
m3 0.0:1/1a:1.1:0:- 0.0:2/2_:-:0:1 0.0:2/2_:-:0:- => c1 1.1? 1.2? | a-
m3 0.0:1/1a:1.1:0:- 0.0:2/2_:-:0:1 - => c1 1.1? 1.2? | a?
# A cut before the entry shows nothing of it: two logs hold the entry after their cuts.
m3 1.1:1/1a:2.1:1:1 1.1:1/1a:1.1:1:1 1.1::1.1:1:1 => c1 2.1? | a?
# What a voter's log shows, the voter holds, whatever its copy lacks: the first took its copy from the
# second, and keeps a stale entry above its base. It and the third, which is not read, are a majority.
m3 1.1:1/1a:2.1:1:2 1.1:2/2_:1.1:1:2 - => c2 2.1? 2.2? | a?
# A voter rebuilt and not yet whole counts with those not read, whatever its copy lacks.
m3 r0.0::-:0:1 0.0:1/1a:-:0:- 0.0::-:0:- => c1 1.1? | a?
# Every entry that carries the key must be refuted: the copies tell of 1.1, and their cuts lie before 2.2.
m3 0.0:1/1a:1.1:0:- 0.0:2/2_,2/2a:-:0:1 0.0:2/2_,2/2a:-:0:1 => c1 1.1? 1.2? 2.2? | a?
# What shows a key completed goes first: 2.2 is committed, and the key is its own.
m3 0.0:1/1a:1.1:0:- 0.0:2/2_,2/2a:2.2:2:1 0.0:2/2_,2/2a:2.2:0:1 => c2 1.1- 1.2+ 2.2+ | a+
# One copy lacks the key of an entry that the two other logs hold, as one altered disk would show it: it
# counts as one. The altered voter's log may hold the entry as well, or nothing.
m3 0.0:1/1a:-:0:1 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- => c1 1.1? | a?
m3 0.0::-:0:1 0.0:1/1a:-:0:- 0.0:1/1a:-:0:- => c1 1.1? | a?
# Five voters: two copies lack the key, and one log does not hold the entry; with one voter unread that
# is a majority, with two it is not.
m3 0.0:1/1a:1.1:0:- 0.0:2/2_:-:0:1 0.0:2/2_:-:0:1 0.0:2/2_:-:0:- - => c1 1.1? 1.2? | a-
m3 0.0:1/1a:1.1:0:- 0.0:2/2_:-:0:1 0.0:2/2_:-:0:1 - - => c1 1.1? 1.2? | a?
# Two logs hold the entry, and three copies lack its key; then a rebuilt voter in place of one of them.
m3 0.0:1/1a:1.1:0:- 0.0:1/1a:-:0:- 2.2::-:0:2 2.2::-:0:2 2.2::-:0:2 => c2 1.1? | a-
m3 0.0:1/1a:1.1:0:- 0.0:1/1a:-:0:- 2.2::-:0:2 2.2::-:0:2 r2.2::-:0:2 => c2 1.1? | a?
# One log holds the entry and one voter is rebuilt: three intact copies lack the key.
m3 0.0:1/1a:1.1:0:- r2.2::-:0:2 2.2::-:0:2 2.2::-:0:2 2.2::-:0:2 => c2 1.1? | a-
";

/// What a line looks like, whatever its numbers are: the shape of each voter, and the signs.
fn shape(e: &Evidence) -> String {
    let mut out = String::new();
    for v in &e.voters {
        let Some(v) = v else {
            out.push_str(" -");
            continue;
        };
        let record = match (v.eligible, v.eligible_through()) {
            (None, _) => '.',
            (_, 0) => 'x',
            (_, i) if i < v.last() => 'p',
            _ => 'e',
        };
        let copy = match v.copy {
            None => '.',
            Some((cut, _)) if cut > v.last() => '>',
            Some((cut, _)) if cut > v.base => 'c',
            _ => 'b',
        };
        let late = v.log.iter().filter(|h| h.accepted > h.term).count();
        let commit = (v.commit > v.base) as u8 + (v.commit == v.last()) as u8;
        write!(
            out,
            " {}{}{}{late}{record}{commit}{copy}",
            if v.rebuilt { "r" } else { "" },
            v.base.min(1),
            v.log.len()
        )
        .expect("a string");
    }
    let verdicts = judge(e);
    for x in &verdicts.entries {
        out.push(x.2.char());
    }
    out.push('|');
    // A key that the copies alone show as not admitted has the sign that its entries give it, so that
    // the file keeps the cases that it had before finding 52.
    for &(key, sign) in &verdicts.keys {
        let open = verdicts.by_copies & key != 0;
        out.push(if open { Sign::Open } else { sign }.char());
    }
    out
}

/// What makes a case of interest: the first of these that it has.
fn sort(e: &Evidence) -> usize {
    let read = || e.voters.iter().flatten();
    let another = |v: &Readable, w: &Readable| {
        (1..=v.last().min(w.last())).any(|i| match (v.term_at(i), w.term_at(i)) {
            (Some(t), Some(u)) => t != u,
            _ => false,
        })
    };
    let sorts = [
        // A copy that another voter may have made.
        read().any(|v| v.applied() > v.base.max(v.commit) && v.base > 0),
        // Two entries of one index.
        read().any(|v| read().any(|w| another(v, w))),
        read().any(|v| v.rebuilt),
        // An entry accepted from a later leader.
        read().any(|v| v.log.iter().any(|h| h.accepted > h.term)),
        read().any(|v| v.base > 0),
        read().any(|v| v.eligible.is_some() && v.eligible_through() < v.last()),
    ];
    sorts.iter().position(|s| *s).unwrap_or(sorts.len())
}

/// `wanted` cases, the same in every run: as many of each sort, of different shapes, each the shortest
/// of its shape.
fn spread(from: impl Iterator<Item = Evidence>, wanted: usize) -> String {
    let mut sorts: BTreeMap<usize, Vec<Evidence>> = BTreeMap::new();
    for e in from {
        sorts.entry(sort(&e)).or_default().push(e);
    }
    let each = wanted.div_ceil(sorts.len());
    sorts
        .into_values()
        .map(|of_a_sort| spread_shapes(of_a_sort, each))
        .collect()
}

fn spread_shapes(from: Vec<Evidence>, wanted: usize) -> String {
    let mut shapes: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for e in from {
        let line = write_case(&e);
        let of = (line.len(), line);
        shapes
            .entry(shape(&e))
            .and_modify(|have| {
                if of < *have {
                    *have = of.clone();
                }
            })
            .or_insert(of);
    }
    let lines: Vec<String> = shapes.into_values().map(|(_, line)| line).collect();
    let mut out = String::new();
    for k in 0..wanted.min(lines.len()) {
        let line = &lines[k * lines.len() / wanted.min(lines.len())];
        let mut e = read_evidence(line.split(" => ").next().expect("a case")).expect("a case");
        // The model gives the voters in ascending order; the file has them in any.
        let n = e.voters.len();
        e.voters.rotate_left(k % n);
        writeln!(out, "{}", write_case(&e)).expect("a string");
    }
    out
}

fn cases_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tessera/verdicts.txt")
}

fn write_cases() -> String {
    let [eligible, mechanism_2] = walk(configurations());
    let mut out = String::from(
        "\
# What a recovered log shows (TESSERA §6.4.4): evidence and verdicts, one case a line.
# Written by crates/mt-conformance/tests/tessera_verdict_model.rs with MANYTALK_UPDATE_GOLDEN=1.
#
#   MECHANISM VOTER ... => cN ENTRY... | KEY...
#
# MECHANISM m3 (1 or 3: a write counts only where it is shown eligible) or m2 (every stored write is
# valid). VOTER - (not read) or [r]BASE.BASETERM:ENTRIES:ELIGIBLE:COMMIT:COPY; ENTRIES from BASE + 1 on
# as TERM/ACCEPTED and a key or _; ELIGIBLE as INDEX.TERM or -; COPY as the cut and the keys of its
# table, or -; r for a voter rebuilt and not yet whole. cN: the highest index shown committed. ENTRY as
# INDEX.TERM, KEY as its letter, each with + (committed), - (not committed) or ? (open). A key may be -
# where its entry is ?: the voters' copies tell of keys, and not of entries. Evidence that contradicts
# itself is refused, and has no verdicts.
#
",
    );
    out.push_str(NAMED);
    out.push_str("#\n# Evidence that the model reaches, under mechanism 1 or 3.\n");
    out.push_str(&spread(eligible.into_keys(), 91));
    out.push_str("# Under mechanism 2.\n");
    out.push_str(&spread(mechanism_2.into_keys(), 25));
    out.push_str("# Five voters.\n");
    out.push_str(&spread(five_voters(&FIVE, 4_000).0.into_iter(), 35));
    out.push_str("# Five voters under mechanism 2.\n");
    let five = Config {
        mechanism_2: true,
        ..FIVE
    };
    out.push_str(&spread(five_voters(&five, 4_000).0.into_iter(), 14));
    out
}

/// Every line of the file says what the function says, and the named cases stand in it as they are
/// written above. With `MANYTALK_UPDATE_GOLDEN=1` the file is written anew.
#[test]
fn the_cases_agree_with_the_function() {
    for line in NAMED.lines().filter(|l| !l.starts_with('#')) {
        let evidence = line.split(" => ").next().expect("a case");
        let e = read_evidence(evidence).unwrap_or_else(|why| panic!("{line}: {why}"));
        assert_eq!(write_case(&e), line, "a case named by hand");
    }
    let path = cases_file();
    if std::env::var_os("MANYTALK_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, write_cases()).expect("the file of cases");
        eprintln!("updated {}", path.display());
    }
    let text = std::fs::read_to_string(&path).expect("the file of cases");
    assert!(text.contains(NAMED), "the file has the named cases");
    let mut cases = 0;
    for (n, line) in (1..).zip(text.lines()) {
        if line.starts_with('#') {
            continue;
        }
        cases += 1;
        let evidence = line.split(" => ").next().expect("a case");
        let e = read_evidence(evidence).unwrap_or_else(|why| panic!("line {n}: {why}"));
        assert_eq!(write_case(&e), line, "line {n}");
    }
    eprintln!("{cases} cases agree");
}

/// The image's tests judge the same cases with the port's own reconciliation: their class holds the
/// lines of the file, all of them and in its order, so that neither side changes a case alone.
#[test]
fn the_image_judges_the_same_cases() {
    let class = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tessera/src/Tessera-Recovery-Tests/TesseraVerdictCasesTest.class.st");
    let source = std::fs::read_to_string(&class).expect("the image's cases");
    let theirs: Vec<&str> = source
        .lines()
        .map(|l| l.trim_start_matches("\t^ '").trim_end_matches('\''))
        .filter(|l| l.contains(" => ") && (l.starts_with("m3 ") || l.starts_with("m2 ")))
        .collect();
    let text = std::fs::read_to_string(cases_file()).expect("the file of cases");
    let ours: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(theirs.len(), ours.len(), "the cases of {}", class.display());
    for (n, (a, b)) in (1..).zip(theirs.iter().zip(&ours)) {
        assert_eq!(a, b, "case {n}: the image's, and the file's");
    }
}

/// What the form does not allow is refused, so that a slip in the file is no case.
#[test]
fn a_malformed_case_is_refused() {
    for line in [
        "m1 - - -",
        "m3 - -",
        "m3 - - - -",
        "m3 - - 0.0:1/1a:-:0",
        "m3 - - 0.0:1/1A:-:0:-",
        "m3 - - 0.0:1/1a:-:2:-",
        "m3 - - 1.1::-:0:-",
        "m3 - - 2.1::-:0:1a",
        "m3 - - 0.0:2/1a:-:0:-",
        "m3 - - 0.0:2/2a,1/2b:-:0:-",
        "m3  - 0.0::-:0:- -",
    ] {
        assert!(read_evidence(line).is_err(), "{line}");
    }
}
