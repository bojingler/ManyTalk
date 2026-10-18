//! Schedule scripts: named checkpoints and the order a test wants them reached.
//!
//! This is the test side of ADR-003's schedule-injection hook. Runtime code and corpus tests
//! name checkpoints (`Checkpoint reach: #beforeClaim`); a [`ScheduleScript`] declares the
//! checkpoints a scenario passes through and happens-before constraints between them. The
//! `--reference` scheduler parks a process that reaches a checkpoint until every predecessor
//! has been reached, which forces interleavings such as §20.11's C1-before-C0 or the §34.3
//! race bullets ("cancellation immediately before and after claim acceptance").
//!
//! A script is validated before a run starts: unknown or duplicate checkpoint names, orders of a
//! checkpoint with itself and cyclic constraints are rejected, because such a script could never
//! complete and the test would hang instead of failing. [`ScheduleProgress`] then tracks a run.
//!
//! Checkpoints have *arrive-and-hold* semantics (ADR-011 A.1): [`ScheduleProgress::arrive`]
//! records the arrival at once and answers whether the process may proceed or must hold while a
//! predecessor has not been arrived at; the scheduler parks a holding process and, after every
//! arrival, wakes the held ones whose predecessors are complete
//! ([`ScheduleProgress::is_released`]). `is_complete` and `remaining` count arrivals, so a
//! process cancelled while holding still completes the script. A name the script does not
//! declare is *unconstrained*: arriving at it proceeds and records nothing (the reference
//! executor treats it as a seeded decision point, the parallel one as a no-op; ADR-011 A.1), so
//! production code may carry checkpoints that only some tests constrain. Each declared name is
//! consumed by one arrival, which is why a script binds names to process roles. [`ScheduleProgress::reach`]
//! is the strict form that fails instead of holding and rejects unknown names; both record the
//! same arrivals.
//!
//! ADR-003 records a gotcha: "park inside primitive X" is ambiguous once cleanups run, so a
//! checkpoint may carry a [`context`](Checkpoint::context) naming the expected frame kind and
//! method; the scheduler can check it when the checkpoint is reached.
//!
//! **Roles** (ADR-011 A.1, rules 1 and 2 from the spike). Real scenarios run the same code in
//! several processes, so a declared name would be consumed by whichever process arrives first.
//! A script therefore binds a name to a *process role* ([`ScheduleScript::checkpoint_for`],
//! [`ScheduleScript::thread`]): the role is matched against the arriving process's name
//! (`Process >> name:`), and a process whose name is not the role passes the checkpoint as if
//! it were undeclared. [`ScheduleScript::thread`] also declares the program order of one role
//! as edges, so `order(afterClaim, beforeClaim)` against `thread(recipient, [beforeClaim,
//! afterClaim])` is a cycle at validation instead of a certain deadlock at run time.
//!
//! **Occurrence-qualified bindings** (ADR-018 I, D17). A role binding consumes the role's first
//! arrival at the name, and a second process of the role arriving there is the script error
//! `AlreadyReached`; but every turn of an actor runs under the actor's name, and the invocations
//! of a parallel collection have no name at all. [`ScheduleScript::checkpoint_for_occurrence`]
//! (`ScheduleScript >> checkpoint:for:occurrence:` in the corpus) therefore binds the *n*-th
//! arrival of the role at the name — "the third turn of `'A'` at `#actorTurnStarted`", or with no
//! role the *n*-th arrival of any process (`checkpoint: #callbackStarted for: nil occurrence:
//! 2`) — and the role's other arrivals there pass unconstrained, as at an undeclared name.
//! [`ScheduleProgress::count_arrival`] counts the arrivals per declared name, so per (role,
//! name); the scheduler does not count the holding process's own re-arrival (a re-executed
//! primitive). Validation is unchanged: a name is declared once, with at most one occurrence.
//!
//! This module moved from `mt-conformance` to `mt-sched` with M2 slice 1 (the scheduler is
//! below the conformance crate in the layer list); `mt_conformance::schedule` re-exports it.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::num::NonZeroU32;

/// A named point in a scenario that the scheduler can hold a process at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Checkpoint {
    name: String,
    context: Option<String>,
    role: Option<String>,
    occurrence: Option<NonZeroU32>,
}

impl Checkpoint {
    /// A checkpoint without frame context, bound to no role.
    pub fn new(name: impl Into<String>) -> Self {
        Checkpoint::full(name, None, None, None)
    }

    /// A checkpoint that must be reached in the given frame context (kind and method, e.g.
    /// `"Unwind ensure:"`), see the module documentation.
    pub fn with_context(name: impl Into<String>, context: impl Into<String>) -> Self {
        Checkpoint::full(name, Some(context.into()), None, None)
    }

    /// A checkpoint bound to the process role `role` (matched against the arriving process's
    /// name); other processes pass it unconstrained.
    pub fn for_role(name: impl Into<String>, role: impl Into<String>) -> Self {
        Checkpoint::full(name, None, Some(role.into()), None)
    }

    /// A checkpoint bound to the `occurrence`-th arrival of the role at the name — of any
    /// process without a role (ADR-018 I); the role's other arrivals pass unconstrained.
    pub fn for_occurrence(
        name: impl Into<String>,
        role: Option<String>,
        occurrence: NonZeroU32,
    ) -> Self {
        Checkpoint::full(name, None, role, Some(occurrence))
    }

    /// A checkpoint with an optional frame context, an optional role and an optional
    /// occurrence.
    pub fn full(
        name: impl Into<String>,
        context: Option<String>,
        role: Option<String>,
        occurrence: Option<NonZeroU32>,
    ) -> Self {
        Checkpoint {
            name: name.into(),
            context,
            role,
            occurrence,
        }
    }

    /// The process role the checkpoint is bound to, if any.
    pub fn role(&self) -> Option<&str> {
        self.role.as_deref()
    }

    /// The arrival of the role the checkpoint binds (ADR-018 I), if it is occurrence-qualified;
    /// `None` binds the role's first arrival, and a second one is `AlreadyReached`.
    pub fn occurrence(&self) -> Option<NonZeroU32> {
        self.occurrence
    }

    /// The checkpoint's name as the corpus spells it (`#beforeClaim` is `"beforeClaim"`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The expected frame kind and method, when the script pins one.
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }
}

/// The result of an arrival (ADR-011 A.1): the arrival has been recorded; `proceed` says whether
/// the process continues now or holds (a managed wait, `WaitReason::Checkpoint`) until every
/// predecessor has been arrived at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    /// Whether the arriving process may proceed; `false` means hold.
    pub proceed: bool,
}

/// Why a script is unusable, or why a checkpoint cannot be reached now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScheduleError {
    /// The same name was declared twice.
    DuplicateCheckpoint(String),
    /// An order, a `reach` or an `arrive` names a checkpoint the script does not declare.
    UnknownCheckpoint(String),
    /// A checkpoint was ordered before itself.
    SelfOrder(String),
    /// The orders contain a cycle; the listed checkpoints (sorted) take part in one.
    Cycle(Vec<String>),
    /// The checkpoint was already reached (arrived at) in this run: a second process arrived at
    /// it. The scheduler lets the holding process itself re-arrive without asking (ADR-011 B.2).
    AlreadyReached(String),
    /// The checkpoint cannot be reached before the listed predecessors (in script order).
    NotReady {
        /// The checkpoint that was reached too early.
        checkpoint: String,
        /// Its predecessors that have not been reached yet.
        pending: Vec<String>,
    },
}

impl fmt::Display for ScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScheduleError::DuplicateCheckpoint(name) => {
                write!(f, "checkpoint #{name} is declared twice")
            }
            ScheduleError::UnknownCheckpoint(name) => write!(f, "unknown checkpoint #{name}"),
            ScheduleError::SelfOrder(name) => {
                write!(f, "checkpoint #{name} is ordered before itself")
            }
            ScheduleError::Cycle(names) => {
                write!(f, "cyclic schedule among #{}", names.join(", #"))
            }
            ScheduleError::AlreadyReached(name) => {
                write!(f, "checkpoint #{name} was already reached")
            }
            ScheduleError::NotReady {
                checkpoint,
                pending,
            } => {
                write!(
                    f,
                    "checkpoint #{checkpoint} reached before #{}",
                    pending.join(", #")
                )
            }
        }
    }
}

impl std::error::Error for ScheduleError {}

/// Checkpoints plus happens-before constraints, built by a test and validated before the run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScheduleScript {
    checkpoints: Vec<Checkpoint>,
    orders: Vec<(String, String)>,
}

impl ScheduleScript {
    /// An empty script (valid; it constrains nothing).
    pub const fn new() -> Self {
        ScheduleScript {
            checkpoints: Vec::new(),
            orders: Vec::new(),
        }
    }

    /// Declares a checkpoint.
    pub fn checkpoint(mut self, name: impl Into<String>) -> Self {
        self.checkpoints.push(Checkpoint::new(name));
        self
    }

    /// Declares a checkpoint pinned to a frame context (see [`Checkpoint::with_context`]).
    pub fn checkpoint_in(mut self, name: impl Into<String>, context: impl Into<String>) -> Self {
        self.checkpoints
            .push(Checkpoint::with_context(name, context));
        self
    }

    /// Declares a checkpoint bound to a process role (see the module documentation).
    pub fn checkpoint_for(mut self, name: impl Into<String>, role: impl Into<String>) -> Self {
        self.checkpoints.push(Checkpoint::for_role(name, role));
        self
    }

    /// Declares a checkpoint bound to the `occurrence`-th arrival of `role` at it — of any
    /// process when `role` is `None` (ADR-018 I; see the module documentation).
    pub fn checkpoint_for_occurrence(
        mut self,
        name: impl Into<String>,
        role: Option<String>,
        occurrence: NonZeroU32,
    ) -> Self {
        self.checkpoints
            .push(Checkpoint::for_occurrence(name, role, occurrence));
        self
    }

    /// Declares a checkpoint with an optional frame context, an optional role and an optional
    /// occurrence (the form the `scheduleInstall` primitive uses).
    pub fn checkpoint_full(
        mut self,
        name: impl Into<String>,
        context: Option<String>,
        role: Option<String>,
        occurrence: Option<NonZeroU32>,
    ) -> Self {
        self.checkpoints
            .push(Checkpoint::full(name, context, role, occurrence));
        self
    }

    /// The program order of one role: declares the names that are not yet declared, binding
    /// them to `role`, and orders them in the given sequence.
    pub fn thread<S: AsRef<str>>(mut self, role: impl Into<String>, names: &[S]) -> Self {
        let role = role.into();
        for name in names {
            if !self.checkpoints.iter().any(|c| c.name == name.as_ref()) {
                self.checkpoints
                    .push(Checkpoint::for_role(name.as_ref(), role.clone()));
            }
        }
        for pair in names.windows(2) {
            self.orders
                .push((pair[0].as_ref().to_owned(), pair[1].as_ref().to_owned()));
        }
        self
    }

    /// Requires `first` to be reached before `then`.
    pub fn order(mut self, first: impl Into<String>, then: impl Into<String>) -> Self {
        self.orders.push((first.into(), then.into()));
        self
    }

    /// Declares the names that are not yet declared and orders them in the given sequence.
    pub fn sequence<S: AsRef<str>>(mut self, names: &[S]) -> Self {
        for name in names {
            if !self.checkpoints.iter().any(|c| c.name == name.as_ref()) {
                self.checkpoints.push(Checkpoint::new(name.as_ref()));
            }
        }
        for pair in names.windows(2) {
            self.orders
                .push((pair[0].as_ref().to_owned(), pair[1].as_ref().to_owned()));
        }
        self
    }

    /// The declared checkpoints, in declaration order.
    pub fn checkpoints(&self) -> &[Checkpoint] {
        &self.checkpoints
    }

    /// The declared `(first, then)` constraints, in declaration order.
    pub fn orders(&self) -> &[(String, String)] {
        &self.orders
    }

    /// Checks names and acyclicity; the result can drive a run.
    pub fn validate(self) -> Result<ValidatedScript, ScheduleError> {
        let mut index: HashMap<String, usize> = HashMap::with_capacity(self.checkpoints.len());
        for (i, checkpoint) in self.checkpoints.iter().enumerate() {
            if index.insert(checkpoint.name.clone(), i).is_some() {
                return Err(ScheduleError::DuplicateCheckpoint(checkpoint.name.clone()));
            }
        }
        let n = self.checkpoints.len();
        let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut successors: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (first, then) in &self.orders {
            let a = *index
                .get(first)
                .ok_or_else(|| ScheduleError::UnknownCheckpoint(first.clone()))?;
            let b = *index
                .get(then)
                .ok_or_else(|| ScheduleError::UnknownCheckpoint(then.clone()))?;
            if a == b {
                return Err(ScheduleError::SelfOrder(first.clone()));
            }
            if !predecessors[b].contains(&a) {
                predecessors[b].push(a);
                successors[a].push(b);
            }
        }
        // Kahn's algorithm, always taking the earliest-declared ready checkpoint: deterministic.
        let mut indegree: Vec<usize> = predecessors.iter().map(Vec::len).collect();
        let mut ready: BTreeSet<usize> = (0..n).filter(|&i| indegree[i] == 0).collect();
        let mut topological = Vec::with_capacity(n);
        while let Some(i) = ready.pop_first() {
            topological.push(i);
            for &s in &successors[i] {
                indegree[s] -= 1;
                if indegree[s] == 0 {
                    ready.insert(s);
                }
            }
        }
        if topological.len() < n {
            // Everything not output is on a cycle or downstream of one; peel off the downstream
            // part (nodes without a successor in the remainder) to report the cycle members.
            let mut remaining: BTreeSet<usize> =
                (0..n).filter(|i| !topological.contains(i)).collect();
            loop {
                let sinks: Vec<usize> = remaining
                    .iter()
                    .copied()
                    .filter(|&i| !successors[i].iter().any(|s| remaining.contains(s)))
                    .collect();
                if sinks.is_empty() {
                    break;
                }
                for sink in sinks {
                    remaining.remove(&sink);
                }
            }
            let mut names: Vec<String> = remaining
                .into_iter()
                .map(|i| self.checkpoints[i].name.clone())
                .collect();
            names.sort();
            return Err(ScheduleError::Cycle(names));
        }
        Ok(ValidatedScript {
            script: self,
            index,
            predecessors,
            topological,
        })
    }
}

/// A [`ScheduleScript`] whose names resolve and whose orders are acyclic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedScript {
    script: ScheduleScript,
    index: HashMap<String, usize>,
    predecessors: Vec<Vec<usize>>,
    topological: Vec<usize>,
}

impl ValidatedScript {
    /// The script as declared.
    pub fn script(&self) -> &ScheduleScript {
        &self.script
    }

    /// The checkpoint named `name`, if declared.
    pub fn checkpoint(&self, name: &str) -> Option<&Checkpoint> {
        self.index.get(name).map(|&i| &self.script.checkpoints[i])
    }

    /// The declaration position of `name` (the payload of `WaitReason::Checkpoint`), if
    /// declared.
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.index.get(name).copied()
    }

    /// One complete order consistent with every constraint (ties broken by declaration order).
    pub fn topological_order(&self) -> Vec<&str> {
        self.topological
            .iter()
            .map(|&i| self.script.checkpoints[i].name.as_str())
            .collect()
    }

    /// The direct predecessors of `name` in declaration order, or `None` for an unknown name.
    pub fn predecessors(&self, name: &str) -> Option<Vec<&str>> {
        let &i = self.index.get(name)?;
        let mut preds = self.predecessors[i].clone();
        preds.sort_unstable();
        Some(
            preds
                .into_iter()
                .map(|p| self.script.checkpoints[p].name.as_str())
                .collect(),
        )
    }

    /// A fresh run with nothing reached yet, borrowing the script.
    pub fn progress(&self) -> ScheduleProgress<'_> {
        ScheduleProgress {
            reached: vec![false; self.script.checkpoints.len()],
            arrivals: vec![0; self.script.checkpoints.len()],
            script: Cow::Borrowed(self),
        }
    }

    /// A fresh run that owns the script (what the scheduler installs runtime-wide).
    pub fn into_progress(self) -> ScheduleProgress<'static> {
        ScheduleProgress {
            reached: vec![false; self.script.checkpoints.len()],
            arrivals: vec![0; self.script.checkpoints.len()],
            script: Cow::Owned(self),
        }
    }
}

/// The state of one run against a [`ValidatedScript`]: which checkpoints have been arrived at
/// (by [`arrive`](Self::arrive) or [`reach`](Self::reach)), and how often the role of each
/// occurrence-qualified binding has arrived at its name ([`count_arrival`](Self::count_arrival)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleProgress<'a> {
    script: Cow<'a, ValidatedScript>,
    reached: Vec<bool>,
    arrivals: Vec<u32>,
}

impl ScheduleProgress<'_> {
    /// The validated script this run is against.
    pub fn validated(&self) -> &ValidatedScript {
        &self.script
    }

    /// Whether `name` has been arrived at (reached).
    pub fn is_reached(&self, name: &str) -> bool {
        self.script
            .index
            .get(name)
            .is_some_and(|&i| self.reached[i])
    }

    /// Predecessors of `name` not reached yet (empty for an unknown name).
    pub fn pending_predecessors(&self, name: &str) -> Vec<&str> {
        let Some(&i) = self.script.index.get(name) else {
            return Vec::new();
        };
        let mut pending: Vec<usize> = self.script.predecessors[i]
            .iter()
            .copied()
            .filter(|&p| !self.reached[p])
            .collect();
        pending.sort_unstable();
        pending
            .into_iter()
            .map(|p| self.script.script.checkpoints[p].name.as_str())
            .collect()
    }

    /// Whether a process arriving at `name` may proceed now: declared, not yet reached, every
    /// predecessor reached. The scheduler parks the process otherwise.
    pub fn is_ready(&self, name: &str) -> bool {
        self.script.index.contains_key(name)
            && !self.is_reached(name)
            && self.pending_predecessors(name).is_empty()
    }

    /// Records that a process arrived at `name` (arrive-and-hold, ADR-011 A.1): the arrival
    /// counts for [`is_complete`](Self::is_complete) and [`remaining`](Self::remaining) at once;
    /// `proceed` is `false` while a predecessor has not been arrived at, and the caller then
    /// parks the process until [`is_released`](Self::is_released) answers `true`. A name the
    /// script does not declare is unconstrained: `proceed` is `true` and nothing is recorded
    /// (see [`is_declared`](Self::is_declared) for the seeded decision point). Fails for a second
    /// arrival at a declared name (`AlreadyReached`); a re-arrival of the holding process itself
    /// is for the scheduler to recognise before asking.
    pub fn arrive(&mut self, name: &str) -> Result<Arrival, ScheduleError> {
        let Some(&i) = self.script.index.get(name) else {
            return Ok(Arrival { proceed: true });
        };
        if self.reached[i] {
            return Err(ScheduleError::AlreadyReached(name.to_owned()));
        }
        self.reached[i] = true;
        Ok(Arrival {
            proceed: self.pending_predecessors(name).is_empty(),
        })
    }

    /// Whether the script declares `name`; an undeclared name is unconstrained (a seeded
    /// decision point in reference mode, a no-op in parallel mode).
    pub fn is_declared(&self, name: &str) -> bool {
        self.script.index.contains_key(name)
    }

    /// Counts one arrival at `name` of a process whose name the binding's role matches (the
    /// caller matched it) and answers whether it is the arrival the script binds there (ADR-018
    /// I): for an occurrence-qualified binding the *n*-th such arrival only — the others pass
    /// unconstrained, as at an undeclared name —, for a binding without an occurrence every
    /// arrival (its first is recorded by [`arrive`](Self::arrive), a second is
    /// `AlreadyReached`, as before), and `false` for an undeclared name. A holding process's
    /// re-arrival is not a new arrival: the scheduler recognises it before counting.
    pub fn count_arrival(&mut self, name: &str) -> bool {
        let Some(&i) = self.script.index.get(name) else {
            return false;
        };
        let Some(occurrence) = self.script.script.checkpoints[i].occurrence else {
            return true;
        };
        self.arrivals[i] = self.arrivals[i].saturating_add(1);
        self.arrivals[i] == occurrence.get()
    }

    /// The arrivals [`count_arrival`](Self::count_arrival) counted at `name` (0 for a binding
    /// without an occurrence and for an undeclared name).
    pub fn arrivals(&self, name: &str) -> u32 {
        self.script.index.get(name).map_or(0, |&i| self.arrivals[i])
    }

    /// Whether a process holding at `name` may be released: the name has been arrived at and
    /// every predecessor too. `false` for an unknown name.
    pub fn is_released(&self, name: &str) -> bool {
        self.is_reached(name) && self.pending_predecessors(name).is_empty()
    }

    /// The checkpoints arrived at but still held (a predecessor is pending), in declaration
    /// order — the ones the scheduler re-checks after every arrival.
    pub fn held(&self) -> Vec<&str> {
        self.script
            .script
            .checkpoints
            .iter()
            .filter(|c| self.is_reached(&c.name) && !self.is_released(&c.name))
            .map(|c| c.name.as_str())
            .collect()
    }

    /// Records that `name` was reached; fails when it is unknown, already reached or not ready
    /// (the strict form: it never holds).
    pub fn reach(&mut self, name: &str) -> Result<(), ScheduleError> {
        let &i = self
            .script
            .index
            .get(name)
            .ok_or_else(|| ScheduleError::UnknownCheckpoint(name.to_owned()))?;
        if self.reached[i] {
            return Err(ScheduleError::AlreadyReached(name.to_owned()));
        }
        let pending = self.pending_predecessors(name);
        if !pending.is_empty() {
            return Err(ScheduleError::NotReady {
                checkpoint: name.to_owned(),
                pending: pending.into_iter().map(str::to_owned).collect(),
            });
        }
        self.reached[i] = true;
        Ok(())
    }

    /// Checkpoints not arrived at yet, in topological order.
    pub fn remaining(&self) -> Vec<&str> {
        self.script
            .topological
            .iter()
            .filter(|&&i| !self.reached[i])
            .map(|&i| self.script.script.checkpoints[i].name.as_str())
            .collect()
    }

    /// Whether every checkpoint has been arrived at (a held process counts).
    pub fn is_complete(&self) -> bool {
        self.reached.iter().all(|&r| r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn empty_script_is_valid_and_complete() {
        let script = ScheduleScript::new().validate().unwrap();
        assert!(script.topological_order().is_empty());
        let progress = script.progress();
        assert!(progress.is_complete());
        assert!(progress.remaining().is_empty());
        assert_eq!(ScheduleScript::default(), ScheduleScript::new());
    }

    #[test]
    fn linear_script_orders_checkpoints() {
        let script = ScheduleScript::new()
            .checkpoint("c1BeforeCommit")
            .checkpoint("c0Commit")
            .order("c1BeforeCommit", "c0Commit")
            .validate()
            .unwrap();
        assert_eq!(
            script.topological_order(),
            vec!["c1BeforeCommit", "c0Commit"]
        );
        assert_eq!(
            script.predecessors("c0Commit"),
            Some(vec!["c1BeforeCommit"])
        );
        assert_eq!(script.predecessors("c1BeforeCommit"), Some(vec![]));
        assert_eq!(script.predecessors("nope"), None);
        assert_eq!(
            script.checkpoint("c0Commit").map(Checkpoint::name),
            Some("c0Commit")
        );
        assert_eq!(script.script().orders().len(), 1);
    }

    #[test]
    fn diamond_respects_every_constraint() {
        let script = ScheduleScript::new()
            .sequence(&["accept", "claim", "handoff"])
            .sequence(&["accept", "cancel", "handoff"])
            .validate()
            .unwrap();
        let order = script.topological_order();
        let pos = |n: &str| order.iter().position(|&x| x == n).unwrap();
        assert_eq!(order.len(), 4);
        assert!(pos("accept") < pos("claim") && pos("accept") < pos("cancel"));
        assert!(pos("claim") < pos("handoff") && pos("cancel") < pos("handoff"));
        assert_eq!(order, vec!["accept", "claim", "cancel", "handoff"]); // declaration order breaks ties
        assert_eq!(
            script.predecessors("handoff"),
            Some(vec!["claim", "cancel"])
        );
        assert_eq!(script.script().checkpoints().len(), 4);
    }

    #[test]
    fn cycle_is_rejected_naming_only_its_members() {
        let err = ScheduleScript::new()
            .sequence(&["upstream", "a", "b", "c", "downstream"])
            .order("c", "a")
            .validate()
            .unwrap_err();
        assert_eq!(err, ScheduleError::Cycle(names(&["a", "b", "c"])));
        assert_eq!(err.to_string(), "cyclic schedule among #a, #b, #c");
        let two_cycle = ScheduleScript::new()
            .sequence(&["x", "y"])
            .order("y", "x")
            .validate();
        assert_eq!(two_cycle, Err(ScheduleError::Cycle(names(&["x", "y"]))));
    }

    #[test]
    fn self_order_unknown_and_duplicate_names_are_rejected() {
        assert_eq!(
            ScheduleScript::new()
                .checkpoint("a")
                .order("a", "a")
                .validate(),
            Err(ScheduleError::SelfOrder("a".to_owned()))
        );
        assert_eq!(
            ScheduleScript::new()
                .checkpoint("a")
                .order("a", "ghost")
                .validate(),
            Err(ScheduleError::UnknownCheckpoint("ghost".to_owned()))
        );
        assert_eq!(
            ScheduleScript::new()
                .checkpoint("a")
                .order("ghost", "a")
                .validate(),
            Err(ScheduleError::UnknownCheckpoint("ghost".to_owned()))
        );
        assert_eq!(
            ScheduleScript::new()
                .checkpoint("a")
                .checkpoint("a")
                .validate(),
            Err(ScheduleError::DuplicateCheckpoint("a".to_owned()))
        );
        assert_eq!(
            ScheduleScript::new()
                .checkpoint("a")
                .checkpoint("a")
                .validate()
                .unwrap_err()
                .to_string(),
            "checkpoint #a is declared twice"
        );
    }

    #[test]
    fn duplicate_orders_are_harmless() {
        let script = ScheduleScript::new()
            .sequence(&["a", "b"])
            .order("a", "b")
            .order("a", "b")
            .validate()
            .unwrap();
        assert_eq!(script.predecessors("b"), Some(vec!["a"]));
        let mut progress = script.progress();
        progress.reach("a").unwrap();
        progress.reach("b").unwrap();
        assert!(progress.is_complete());
    }

    #[test]
    fn progress_enforces_predecessors_and_single_reach() {
        let script = ScheduleScript::new()
            .sequence(&["beforeClaim", "claim", "afterClaim"])
            .validate()
            .unwrap();
        let mut progress = script.progress();
        assert!(progress.is_ready("beforeClaim"));
        assert!(!progress.is_ready("claim"));
        assert_eq!(
            progress.reach("afterClaim"),
            Err(ScheduleError::NotReady {
                checkpoint: "afterClaim".to_owned(),
                pending: names(&["claim"])
            })
        );
        assert_eq!(
            progress.reach("afterClaim").unwrap_err().to_string(),
            "checkpoint #afterClaim reached before #claim"
        );
        progress.reach("beforeClaim").unwrap();
        assert_eq!(
            progress.reach("beforeClaim"),
            Err(ScheduleError::AlreadyReached("beforeClaim".to_owned()))
        );
        assert_eq!(
            progress.reach("nowhere"),
            Err(ScheduleError::UnknownCheckpoint("nowhere".to_owned()))
        );
        assert!(progress.is_reached("beforeClaim"));
        assert!(progress.is_ready("claim"));
        assert_eq!(progress.remaining(), vec!["claim", "afterClaim"]);
        progress.reach("claim").unwrap();
        progress.reach("afterClaim").unwrap();
        assert!(progress.is_complete());
        assert!(!progress.is_ready("claim"));
    }

    #[test]
    fn arrive_records_the_arrival_and_decides_the_hold_separately() {
        // §20.11's C1-before-C0 as a script: the process arriving at c0Commit first holds.
        let script = ScheduleScript::new()
            .sequence(&["c1BeforeCommit", "c0Commit", "done"])
            .validate()
            .unwrap();
        let mut progress = script.progress();
        assert_eq!(
            progress.arrive("c0Commit"),
            Ok(Arrival { proceed: false }),
            "arrived, but must hold for c1BeforeCommit"
        );
        assert!(progress.is_reached("c0Commit"));
        assert!(!progress.is_released("c0Commit"));
        assert_eq!(progress.held(), vec!["c0Commit"]);
        assert_eq!(
            progress.remaining(),
            vec!["c1BeforeCommit", "done"],
            "an arrival counts even while holding"
        );
        assert_eq!(
            progress.arrive("c0Commit"),
            Err(ScheduleError::AlreadyReached("c0Commit".to_owned())),
            "a second process at an arrived name is a script error"
        );
        assert_eq!(
            progress.arrive("nowhere"),
            Ok(Arrival { proceed: true }),
            "an undeclared name is unconstrained, never an error"
        );
        assert!(!progress.is_declared("nowhere") && progress.is_declared("done"));
        assert!(!progress.is_reached("nowhere"), "and records nothing");
        assert_eq!(
            progress.arrive("c1BeforeCommit"),
            Ok(Arrival { proceed: true })
        );
        assert!(
            progress.is_released("c0Commit"),
            "the arrival of its predecessor releases the held process"
        );
        assert!(progress.held().is_empty());
        assert!(!progress.is_complete());
        // A process cancelled while holding has still arrived: the script completes.
        assert_eq!(progress.arrive("done"), Ok(Arrival { proceed: true }));
        assert!(progress.is_complete());
        assert!(progress.remaining().is_empty());
        assert!(!progress.is_released("nowhere"));
        // reach and arrive share the record of arrivals.
        let mut strict = script.progress();
        strict.reach("c1BeforeCommit").unwrap();
        assert_eq!(
            strict.arrive("c1BeforeCommit"),
            Err(ScheduleError::AlreadyReached("c1BeforeCommit".to_owned()))
        );
        assert_eq!(strict.arrive("c0Commit"), Ok(Arrival { proceed: true }));
        assert_eq!(
            strict.reach("c0Commit"),
            Err(ScheduleError::AlreadyReached("c0Commit".to_owned()))
        );
    }

    #[test]
    fn independent_checkpoints_may_be_reached_in_any_order() {
        let script = ScheduleScript::new()
            .checkpoint("a")
            .checkpoint("b")
            .validate()
            .unwrap();
        let mut progress = script.progress();
        assert_eq!(progress.pending_predecessors("b"), Vec::<&str>::new());
        progress.reach("b").unwrap();
        progress.reach("a").unwrap();
        assert!(progress.is_complete());
        assert!(progress.pending_predecessors("unknown").is_empty());
        assert!(!progress.is_ready("unknown"));
    }

    #[test]
    fn pending_predecessors_shrink_as_they_are_reached() {
        let script = ScheduleScript::new()
            .sequence(&["accept", "claim", "handoff"])
            .sequence(&["accept", "cancel", "handoff"])
            .validate()
            .unwrap();
        let mut progress = script.progress();
        assert_eq!(
            progress.pending_predecessors("handoff"),
            vec!["claim", "cancel"]
        );
        progress.reach("accept").unwrap();
        progress.reach("cancel").unwrap();
        assert_eq!(progress.pending_predecessors("handoff"), vec!["claim"]);
        assert_eq!(progress.remaining(), vec!["claim", "handoff"]);
    }

    #[test]
    fn checkpoint_context_round_trips() {
        let script = ScheduleScript::new()
            .checkpoint_in("parkInEnsure", "Unwind ensure:")
            .checkpoint("plain")
            .validate()
            .unwrap();
        assert_eq!(
            script
                .checkpoint("parkInEnsure")
                .and_then(Checkpoint::context),
            Some("Unwind ensure:")
        );
        assert_eq!(
            script.checkpoint("plain").and_then(Checkpoint::context),
            None
        );
        assert_eq!(
            Checkpoint::with_context("x", "y"),
            Checkpoint {
                name: "x".into(),
                context: Some("y".into()),
                role: None,
                occurrence: None,
            }
        );
    }

    #[test]
    fn sequence_does_not_redeclare_known_checkpoints() {
        let script = ScheduleScript::new()
            .checkpoint_in("a", "ctx")
            .sequence(&["a", "b"])
            .validate()
            .unwrap();
        assert_eq!(script.script().checkpoints().len(), 2);
        assert_eq!(
            script.checkpoint("a").and_then(Checkpoint::context),
            Some("ctx")
        );
    }

    #[test]
    fn roles_bind_names_to_processes_and_threads_add_program_order() {
        // Spike pitfall 1 and 2 (ADR-011 A.1 rules 1, 2): a per-role sequence is an edge set.
        let script = ScheduleScript::new()
            .thread("recipient", &["beforeClaim", "afterClaim"])
            .checkpoint_for("beforeAbandon", "producer")
            .order("afterClaim", "beforeAbandon")
            .validate()
            .unwrap();
        assert_eq!(
            script.checkpoint("beforeClaim").and_then(Checkpoint::role),
            Some("recipient")
        );
        assert_eq!(
            script
                .checkpoint("beforeAbandon")
                .and_then(Checkpoint::role),
            Some("producer")
        );
        assert_eq!(script.index_of("afterClaim"), Some(1));
        assert_eq!(script.index_of("nowhere"), None);
        assert_eq!(
            script.topological_order(),
            vec!["beforeClaim", "afterClaim", "beforeAbandon"]
        );
        // The impossible order against program order is a cycle, not a deadlock.
        let err = ScheduleScript::new()
            .thread("recipient", &["beforeClaim", "afterClaim"])
            .order("afterClaim", "beforeClaim")
            .validate()
            .unwrap_err();
        assert_eq!(
            err,
            ScheduleError::Cycle(names(&["afterClaim", "beforeClaim"]))
        );
        // `thread` does not redeclare a name that already exists (its role stays).
        let script = ScheduleScript::new()
            .checkpoint("a")
            .thread("r", &["a", "b"])
            .validate()
            .unwrap();
        assert_eq!(script.checkpoint("a").and_then(Checkpoint::role), None);
        assert_eq!(script.checkpoint("b").and_then(Checkpoint::role), Some("r"));
        assert_eq!(
            Checkpoint::full("n", Some("ctx".into()), Some("role".into()), None),
            Checkpoint {
                name: "n".into(),
                context: Some("ctx".into()),
                role: Some("role".into()),
                occurrence: None,
            }
        );
    }

    fn nth(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).expect("a positive occurrence")
    }

    #[test]
    fn occurrence_bindings_count_the_roles_arrivals_and_bind_only_the_nth() {
        // ADR-018 I: "the third turn of 'A' at #actorTurnStarted", and the second arrival of any
        // process at #callbackStarted (no role).
        let script = ScheduleScript::new()
            .checkpoint_for_occurrence("actorTurnStarted", Some("A".into()), nth(3))
            .checkpoint_for_occurrence("callbackStarted", None, nth(2))
            .checkpoint_for("plain", "A")
            .order("callbackStarted", "actorTurnStarted")
            .validate()
            .unwrap();
        assert_eq!(
            script
                .checkpoint("actorTurnStarted")
                .and_then(Checkpoint::occurrence),
            Some(nth(3))
        );
        assert_eq!(
            script
                .checkpoint("actorTurnStarted")
                .and_then(Checkpoint::role),
            Some("A")
        );
        assert_eq!(
            script
                .checkpoint("callbackStarted")
                .and_then(Checkpoint::role),
            None
        );
        assert_eq!(
            script.checkpoint("plain").and_then(Checkpoint::occurrence),
            None
        );
        let mut progress = script.progress();
        // The first two arrivals of the role pass unconstrained (counted, nothing recorded).
        assert!(!progress.count_arrival("actorTurnStarted"));
        assert!(!progress.count_arrival("actorTurnStarted"));
        assert!(!progress.is_reached("actorTurnStarted"));
        assert_eq!(progress.arrivals("actorTurnStarted"), 2);
        // The third is the bound one: it is arrived at, and holds for its predecessor.
        assert!(progress.count_arrival("actorTurnStarted"));
        assert_eq!(
            progress.arrive("actorTurnStarted"),
            Ok(Arrival { proceed: false })
        );
        // Later arrivals of the role pass unconstrained again, never AlreadyReached.
        assert!(!progress.count_arrival("actorTurnStarted"));
        assert_eq!(progress.arrivals("actorTurnStarted"), 4);
        // Without a role every arrival counts: the second binds.
        assert!(!progress.count_arrival("callbackStarted"));
        assert!(progress.count_arrival("callbackStarted"));
        assert_eq!(
            progress.arrive("callbackStarted"),
            Ok(Arrival { proceed: true })
        );
        assert!(progress.is_released("actorTurnStarted"));
        // A binding without an occurrence binds every arrival the caller counts (its first is
        // recorded, a second is AlreadyReached as before); undeclared names bind nothing.
        assert!(progress.count_arrival("plain"));
        assert_eq!(progress.arrivals("plain"), 0);
        assert!(!progress.count_arrival("undeclared"));
        assert_eq!(progress.arrivals("undeclared"), 0);
        assert_eq!(progress.remaining(), vec!["plain"]);
        // Validation is unchanged: a name is declared once, whatever its occurrences.
        assert_eq!(
            ScheduleScript::new()
                .checkpoint_for_occurrence("x", Some("r".into()), nth(1))
                .checkpoint_for_occurrence("x", Some("r".into()), nth(2))
                .validate(),
            Err(ScheduleError::DuplicateCheckpoint("x".to_owned()))
        );
        assert_eq!(
            ScheduleScript::new()
                .checkpoint_full("y", Some("ctx".into()), Some("r".into()), Some(nth(2)))
                .validate()
                .unwrap()
                .checkpoint("y"),
            Some(&Checkpoint::full(
                "y",
                Some("ctx".into()),
                Some("r".into()),
                Some(nth(2))
            ))
        );
        // A fresh run counts from zero.
        assert_eq!(script.progress().arrivals("actorTurnStarted"), 0);
    }

    #[test]
    fn an_owned_progress_behaves_like_a_borrowed_one() {
        let validated = ScheduleScript::new()
            .sequence(&["a", "b"])
            .validate()
            .unwrap();
        let mut borrowed = validated.progress();
        let mut owned = validated.clone().into_progress();
        assert_eq!(borrowed.arrive("b"), owned.arrive("b"));
        assert_eq!(borrowed.held(), owned.held());
        assert_eq!(owned.validated().topological_order(), vec!["a", "b"]);
        assert_eq!(borrowed.arrive("a"), Ok(Arrival { proceed: true }));
        assert_eq!(owned.arrive("a"), Ok(Arrival { proceed: true }));
        assert!(owned.is_complete() && borrowed.is_complete());
    }
}
