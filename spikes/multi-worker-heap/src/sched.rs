//! Spike 2 — a checkpoint scheduler and an allocation-class ledger on a two-process toy.
//!
//! The scheduler is single-threaded and deterministic: a process is a list of phases, each
//! guarded by an optional `Checkpoint reach: #name`; a [`Script`] (the vocabulary of
//! `crates/mt-conformance/src/schedule.rs`: `checkpoint`, `order`, `sequence`, `validate`) says
//! which checkpoints must be reached before which; a process whose next checkpoint is not ready
//! is parked (not runnable); among the runnable processes a seeded PRNG chooses. Unknown names
//! are unconstrained, so a script only names the few checkpoints a scenario pins.
use crate::Rng;
use std::collections::{BTreeSet, HashMap};

// ------------------------------------------------------------------ scripts
#[derive(Clone, Debug, Default)]
pub struct Script { checkpoints: Vec<String>, orders: Vec<(String, String)> }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError { Duplicate(String), Unknown(String), SelfOrder(String), Cycle(Vec<String>) }
#[derive(Clone, Debug)]
pub struct Validated { names: Vec<String>, index: HashMap<String, usize>, preds: Vec<Vec<usize>> }

impl Script {
    pub fn new() -> Script { Script::default() }
    pub fn checkpoint(mut self, name: &str) -> Script { self.checkpoints.push(name.into()); self }
    pub fn order(mut self, first: &str, then: &str) -> Script { self.orders.push((first.into(), then.into())); self }
    /// Declares the names not yet declared and orders them in the given sequence.
    pub fn sequence(mut self, names: &[&str]) -> Script {
        for n in names { if !self.checkpoints.iter().any(|c| c == n) { self.checkpoints.push((*n).into()); } }
        for w in names.windows(2) { self.orders.push((w[0].into(), w[1].into())); }
        self
    }
    /// Names must resolve, nothing is ordered before itself, the orders are acyclic (Kahn).
    pub fn validate(self) -> Result<Validated, ScriptError> {
        let mut index = HashMap::new();
        for (i, c) in self.checkpoints.iter().enumerate() {
            if index.insert(c.clone(), i).is_some() { return Err(ScriptError::Duplicate(c.clone())); }
        }
        let n = self.checkpoints.len();
        let mut preds = vec![Vec::new(); n];
        for (a, b) in &self.orders {
            let (ia, ib) = (*index.get(a).ok_or_else(|| ScriptError::Unknown(a.clone()))?, *index.get(b).ok_or_else(|| ScriptError::Unknown(b.clone()))?);
            if ia == ib { return Err(ScriptError::SelfOrder(a.clone())); }
            if !preds[ib].contains(&ia) { preds[ib].push(ia); }
        }
        let mut indegree: Vec<usize> = preds.iter().map(Vec::len).collect();
        let mut ready: BTreeSet<usize> = (0..n).filter(|&i| indegree[i] == 0).collect();
        let mut done = 0;
        while let Some(i) = ready.pop_first() {
            done += 1;
            for (j, p) in preds.iter().enumerate() { if p.contains(&i) { indegree[j] -= 1; if indegree[j] == 0 { ready.insert(j); } } }
        }
        if done < n {
            let mut cyc: Vec<String> = (0..n).filter(|&i| indegree[i] > 0).map(|i| self.checkpoints[i].clone()).collect();
            cyc.sort();
            return Err(ScriptError::Cycle(cyc));
        }
        Ok(Validated { names: self.checkpoints, index, preds })
    }
}

/// What a process arriving at a checkpoint finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status { Unconstrained, Ready, Pending(Vec<String>), AlreadyReached }
pub struct Progress<'a> { script: &'a Validated, reached: Vec<bool> }
impl Validated {
    pub fn progress(&self) -> Progress<'_> { Progress { script: self, reached: vec![false; self.names.len()] } }
}
impl Progress<'_> {
    pub fn status(&self, name: &str) -> Status {
        let Some(&i) = self.script.index.get(name) else { return Status::Unconstrained };
        if self.reached[i] { return Status::AlreadyReached; }
        let pending: Vec<String> = self.script.preds[i].iter().filter(|&&p| !self.reached[p]).map(|&p| self.script.names[p].clone()).collect();
        if pending.is_empty() { Status::Ready } else { Status::Pending(pending) }
    }
    fn reach(&mut self, name: &str) { if let Some(&i) = self.script.index.get(name) { self.reached[i] = true; } }
}

// ------------------------------------------------------------------ processes and the run
pub struct Phase { pub checkpoint: Option<&'static str>, pub body: Box<dyn FnMut(&mut World)> }
pub struct Process { pub label: &'static str, pub phases: Vec<Phase>, pub next: usize }
impl Process {
    pub fn new(label: &'static str) -> Process { Process { label, phases: Vec::new(), next: 0 } }
    /// A phase that starts with `Checkpoint reach: #checkpoint`.
    pub fn at(mut self, checkpoint: &'static str, body: impl FnMut(&mut World) + 'static) -> Process {
        self.phases.push(Phase { checkpoint: Some(checkpoint), body: Box::new(body) });
        self
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Parked { pub process: String, pub checkpoint: String, pub pending: Vec<String> }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Run { Completed { trace: Vec<String> }, Deadlock { trace: Vec<String>, parked: Vec<Parked> } }

/// Runs the processes to completion or to a deadlock; the trace lists `label:checkpoint` events.
pub fn run(script: &Validated, seed: u64, procs: &mut [Process], world: &mut World) -> Run {
    let mut rng = Rng(seed);
    let mut progress = script.progress();
    let mut trace = Vec::new();
    loop {
        let runnable: Vec<usize> = procs.iter().enumerate()
            .filter(|(_, p)| p.next < p.phases.len() && matches!(p.phases[p.next].checkpoint.map_or(Status::Unconstrained, |c| progress.status(c)), Status::Unconstrained | Status::Ready))
            .map(|(i, _)| i).collect();
        if runnable.is_empty() {
            let parked: Vec<Parked> = procs.iter().filter(|p| p.next < p.phases.len()).map(|p| {
                let cp = p.phases[p.next].checkpoint.unwrap_or("");
                let pending = match progress.status(cp) { Status::Pending(v) => v, Status::AlreadyReached => vec!["<already reached>".into()], _ => vec![] };
                Parked { process: p.label.into(), checkpoint: cp.into(), pending }
            }).collect();
            return if parked.is_empty() { Run::Completed { trace } } else { Run::Deadlock { trace, parked } };
        }
        let i = if runnable.len() == 1 { runnable[0] } else { runnable[rng.below(runnable.len() as u64) as usize] };
        let p = &mut procs[i];
        let phase = &mut p.phases[p.next];
        if let Some(cp) = phase.checkpoint { progress.reach(cp); trace.push(format!("{}:{cp}", p.label)); }
        (phase.body)(world);
        p.next += 1;
    }
}

// ------------------------------------------------------------------ the toy world
/// §4.20.5: claim and abandonment are ordered against the same endpoint state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Endpoint { Published, Claimed(&'static str), Abandoned }
#[derive(Default)]
pub struct World { pub endpoint: Option<Endpoint>, pub ledger: Ledger, pub log: Vec<String> }
impl World {
    pub fn with_endpoint() -> World { World { endpoint: Some(Endpoint::Published), ..World::default() } }
    pub fn claim(&mut self, who: &'static str) -> Result<(), &'static str> {
        match self.endpoint { Some(Endpoint::Published) => { self.endpoint = Some(Endpoint::Claimed(who)); Ok(()) } Some(Endpoint::Claimed(_)) => Err("already claimed"), Some(Endpoint::Abandoned) => Err("no unit: abandoned"), None => Err("no endpoint") }
    }
    pub fn abandon(&mut self) -> Result<(), &'static str> {
        match self.endpoint { Some(Endpoint::Published) => { self.endpoint = Some(Endpoint::Abandoned); Ok(()) } Some(Endpoint::Claimed(_)) => Err("delivered: cannot discard"), Some(Endpoint::Abandoned) => Err("already abandoned"), None => Err("no endpoint") }
    }
}
/// The recipient: claims between `#beforeClaim` and `#afterClaim`.
pub fn recipient() -> Process {
    Process::new("P").at("beforeClaim", |w| { let r = w.claim("P"); w.log.push(format!("P claim -> {r:?}")); }).at("afterClaim", |_| {})
}
/// The producer: abandons between `#beforeAbandon` and `#afterAbandon`.
pub fn producer() -> Process {
    Process::new("Q").at("beforeAbandon", |w| { let r = w.abandon(); w.log.push(format!("Q abandon -> {r:?}")); }).at("afterAbandon", |_| {})
}

// ------------------------------------------------------------------ ledger, classes, governor
/// §27.6.1 allocation classes (`crates/mt-conformance/src/fault.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocationClass { Application, Admission, Settlement, Reporting }
/// The seven injection points of §27.6.10, rows X-27.6.10-01..07.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InjectionPoint { BeforeCompoundAcceptance, AfterChildAcceptance, DuringFailureEncoding, DuringTransferCollectionAssembly, DuringNestedLeaseReturn, AfterLevel0EffectPublished, DuringAggregateConstruction }
/// Fails the `nth` allocation of `class` at `point`, exactly once.
#[derive(Clone, Debug)]
pub struct Governor { pub point: InjectionPoint, pub class: AllocationClass, pub nth: u64, pub seen: u64, pub fired: bool }
impl Governor {
    pub fn new(point: InjectionPoint, class: AllocationClass, nth: u64) -> Governor { assert!(nth >= 1); Governor { point, class, nth, seen: 0, fired: false } }
    fn should_fail(&mut self, point: InjectionPoint, class: AllocationClass) -> bool {
        if point != self.point || class != self.class { return false; }
        self.seen += 1;
        if self.seen == self.nth { self.fired = true; true } else { false }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exhausted(pub InjectionPoint, pub AllocationClass);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Succeeded, SafeFailure(InjectionPoint, AllocationClass) }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Child { pub outcome: Option<Outcome>, pub settled: bool, pub lease_returned: bool, pub authority_returned: bool, pub app_effects: u32 }
/// Counts of what admission establishes; row 01 asserts they are unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Footprint { pub children: usize, pub leases_out: u32, pub endpoints: u32, pub authority_moved: u32, pub settlement_reserved: u32 }
#[derive(Default)]
pub struct Ledger {
    pub governor: Option<Governor>,
    /// Every allocation attempt: point, class, granted.
    pub attempts: Vec<(InjectionPoint, AllocationClass, bool)>,
    pub children: Vec<Child>,
    pub footprint: Footprint,
    settling: bool,
}
impl Ledger {
    pub fn with_governor(governor: Governor) -> Ledger { Ledger { governor: Some(governor), ..Ledger::default() } }
    /// Every runtime allocation names its class and the point it happens at; the governor decides.
    pub fn allocate(&mut self, point: InjectionPoint, class: AllocationClass) -> Result<(), Exhausted> {
        assert!(!self.settling && class != AllocationClass::Settlement, "settlement must never allocate (§27.6.8)");
        let fail = self.governor.as_mut().is_some_and(|g| g.should_fail(point, class));
        self.attempts.push((point, class, !fail));
        if fail { Err(Exhausted(point, class)) } else { Ok(()) }
    }
    /// The toy "spawn a child" facility: validate → reserve (admission record and settlement
    /// capacity) → accept atomically (child record, lease, endpoint, authority) → application
    /// storage → body → settle without allocation.
    pub fn spawn_child(&mut self, body: impl FnOnce(&mut Ledger, usize) -> Result<(), Exhausted>) -> Result<usize, Exhausted> {
        self.allocate(InjectionPoint::BeforeCompoundAcceptance, AllocationClass::Admission)?;
        self.footprint.settlement_reserved += 1;
        let id = self.children.len();
        self.children.push(Child::default());
        self.footprint.children += 1; self.footprint.leases_out += 1; self.footprint.endpoints += 1; self.footprint.authority_moved += 1;
        let outcome = match self.allocate(InjectionPoint::AfterChildAcceptance, AllocationClass::Application) {
            Err(e) => Outcome::SafeFailure(e.0, e.1), // minimal representation: no allocation
            Ok(()) => match body(self, id) { Ok(()) => Outcome::Succeeded, Err(e) => Outcome::SafeFailure(e.0, e.1) },
        };
        self.children[id].outcome = Some(outcome);
        self.settle(id);
        Ok(id)
    }
    fn settle(&mut self, id: usize) {
        self.settling = true;
        assert!(self.footprint.settlement_reserved > 0, "settlement capacity was reserved at admission");
        self.footprint.settlement_reserved -= 1;
        self.footprint.leases_out -= 1; self.footprint.endpoints -= 1; self.footprint.authority_moved -= 1;
        let c = &mut self.children[id];
        c.lease_returned = true; c.authority_returned = true; c.settled = true;
        self.settling = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AllocationClass::*;
    use InjectionPoint::*;

    fn race(script: Script, seed: u64) -> (Run, World) {
        let v = script.validate().unwrap();
        let mut world = World::with_endpoint();
        let run = run(&v, seed, &mut [recipient(), producer()], &mut world);
        (run, world)
    }

    #[test]
    fn claim_first_script_delivers_the_unit_for_every_seed() {
        for seed in 0..8 {
            let (run, world) = race(Script::new().sequence(&["afterClaim", "beforeAbandon"]), seed);
            assert!(matches!(run, Run::Completed { .. }));
            assert_eq!(world.endpoint, Some(Endpoint::Claimed("P")));
            assert_eq!(world.log, ["P claim -> Ok(())", "Q abandon -> Err(\"delivered: cannot discard\")"]);
        }
    }
    #[test]
    fn abandon_first_script_discards_the_unit_for_every_seed() {
        for seed in 0..8 {
            let (run, world) = race(Script::new().sequence(&["afterAbandon", "beforeClaim"]), seed);
            let Run::Completed { trace } = run else { panic!("deadlock") };
            assert_eq!(trace, ["Q:beforeAbandon", "Q:afterAbandon", "P:beforeClaim", "P:afterClaim"]);
            assert_eq!(world.endpoint, Some(Endpoint::Abandoned));
            assert_eq!(world.log, ["Q abandon -> Ok(())", "P claim -> Err(\"no unit: abandoned\")"]);
        }
    }
    #[test]
    fn unconstrained_script_replays_per_seed_and_varies_across_seeds() {
        let mut outcomes = std::collections::BTreeSet::new();
        let mut traces = std::collections::BTreeSet::new();
        for seed in 0..32 {
            let (a, wa) = race(Script::new(), seed);
            let (b, wb) = race(Script::new(), seed);
            assert_eq!(a, b, "same seed, same interleaving");
            assert_eq!(wa.log, wb.log);
            outcomes.insert(wa.endpoint);
            traces.insert(a);
            assert!(wa.log.iter().filter(|l| l.contains("Ok(())")).count() == 1, "exactly one of claim and abandonment accepts");
        }
        assert_eq!(outcomes.len(), 2, "both §4.20.5 outcomes occur across seeds");
        assert!(traces.len() >= 3, "{} distinct interleavings", traces.len());
    }
    #[test]
    fn cyclic_script_is_rejected_at_validation() {
        assert_eq!(Script::new().sequence(&["a", "b", "c"]).order("c", "a").validate().err(), Some(ScriptError::Cycle(vec!["a".into(), "b".into(), "c".into()])));
        assert_eq!(Script::new().checkpoint("a").order("a", "a").validate().err(), Some(ScriptError::SelfOrder("a".into())));
        assert_eq!(Script::new().checkpoint("a").order("a", "ghost").validate().err(), Some(ScriptError::Unknown("ghost".into())));
        assert_eq!(Script::new().checkpoint("a").checkpoint("a").validate().err(), Some(ScriptError::Duplicate("a".into())));
    }
    #[test]
    fn program_order_deadlock_is_reported_not_hung() {
        // Acyclic as a script, impossible as a run: P reaches #beforeClaim before #afterClaim.
        let (run, world) = race(Script::new().sequence(&["afterClaim", "beforeClaim"]), 1);
        let Run::Deadlock { trace, parked } = run else { panic!("expected a deadlock") };
        assert_eq!(trace, ["Q:beforeAbandon", "Q:afterAbandon"]);
        assert_eq!(parked, [Parked { process: "P".into(), checkpoint: "beforeClaim".into(), pending: vec!["afterClaim".into()] }]);
        assert_eq!(world.endpoint, Some(Endpoint::Abandoned));
    }
    #[test]
    fn a_checkpoint_name_shared_by_two_processes_parks_the_second_arrival() {
        let v = Script::new().sequence(&["beforeClaim", "afterClaim"]).validate().unwrap();
        let mut world = World::with_endpoint();
        let twin = Process::new("P2").at("beforeClaim", |_| {}).at("afterClaim", |_| {});
        let run = run(&v, 3, &mut [recipient(), twin], &mut world);
        let Run::Deadlock { parked, .. } = run else { panic!("expected the second arrival to park forever") };
        assert_eq!(parked.len(), 1);
        assert_eq!(parked[0].pending, ["<already reached>"]);
    }

    #[test]
    fn row_01_failure_before_compound_acceptance_establishes_nothing() {
        let mut ledger = Ledger::with_governor(Governor::new(BeforeCompoundAcceptance, Admission, 1));
        let before = ledger.footprint.clone();
        let r = ledger.spawn_child(|_, _| panic!("the body never runs"));
        assert_eq!(r, Err(Exhausted(BeforeCompoundAcceptance, Admission)));
        assert_eq!(ledger.footprint, before);
        assert!(ledger.children.is_empty());
        assert!(ledger.governor.as_ref().unwrap().fired, "the test is not vacuous");
        assert_eq!(ledger.attempts, [(BeforeCompoundAcceptance, Admission, false)]);
    }
    #[test]
    fn row_02_failure_after_child_acceptance_records_a_safe_failure_and_settles() {
        let mut ledger = Ledger::with_governor(Governor::new(AfterChildAcceptance, Application, 1));
        let mut ran = false;
        let id = ledger.spawn_child(|_, _| { ran = true; Ok(()) }).unwrap();
        assert!(!ran, "application execution never started");
        let child = &ledger.children[id];
        assert_eq!(child, &Child { outcome: Some(Outcome::SafeFailure(AfterChildAcceptance, Application)), settled: true, lease_returned: true, authority_returned: true, app_effects: 0 });
        assert_eq!(ledger.footprint, Footprint { children: 1, ..Footprint::default() });
        assert!(ledger.governor.as_ref().unwrap().fired);
        assert!(ledger.attempts.iter().filter(|a| a.0 == AfterChildAcceptance).count() == 1);
    }
    #[test]
    fn nth_counts_only_matching_allocations() {
        let mut ledger = Ledger::with_governor(Governor::new(BeforeCompoundAcceptance, Admission, 2));
        assert_eq!(ledger.spawn_child(|l, c| { l.children[c].app_effects += 1; l.allocate(DuringFailureEncoding, Reporting) }), Ok(0));
        assert_eq!(ledger.spawn_child(|_, _| Ok(())), Err(Exhausted(BeforeCompoundAcceptance, Admission)));
        assert_eq!(ledger.children.len(), 1);
        assert_eq!(ledger.children[0].outcome, Some(Outcome::Succeeded));
        assert_eq!(ledger.governor.as_ref().unwrap().seen, 2);
    }
    #[test]
    #[should_panic(expected = "settlement must never allocate")]
    fn settlement_class_allocation_is_a_runtime_bug() {
        Ledger::default().allocate(DuringNestedLeaseReturn, Settlement).unwrap();
    }
}
