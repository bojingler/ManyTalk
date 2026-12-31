//! The evaluations of initialization rules a process is part of (§4.9.4, §4.9.5, §6.4; ADR-021
//! F.1's amendment): what the [`NativeKind::RuleExtent`] frames on its stack and the evaluations
//! its creator handed it say.

use mt_core::Oop;

use crate::{AtomicPhase, FrameKind, Marker, NativeKind, Process, ProcessKind, RuleScope};

impl Process {
    /// Begins the extent of a rule of `facility` over the receiver and the `arity` arguments on
    /// top of the stack. A write-once rule makes the process one of kind [`ProcessKind::Rule`].
    pub fn begin_rule(&mut self, facility: Oop, scope: RuleScope, arity: usize) {
        let outer = self.kind == ProcessKind::Rule;
        if scope == RuleScope::WriteOnce {
            self.kind = ProcessKind::Rule;
        }
        self.push_native(
            NativeKind::RuleExtent {
                facility,
                scope,
                outer,
            },
            Marker::RuntimeCleanup,
            arity,
        );
    }

    /// Whether an evaluation of `facility`'s rule is in progress in the process (§4.9.4, §6.4): one
    /// it began, or a write-once rule's during which it was created as a structured child. A
    /// process-local rule is not handed on: the child has a binding of its own.
    pub fn evaluates(&self, facility: Oop) -> bool {
        self.rules.iter().any(|&(of, _)| of == facility)
            || self.frames.iter().any(|f| {
                matches!(
                    f.kind,
                    FrameKind::Native(NativeKind::RuleExtent { facility: of, .. }) if of == facility
                )
            })
    }

    /// Makes the process, a structured child being materialised, part of the evaluation of
    /// `facility`'s write-once rule (§4.9.4). With `restricts` the rule holds it to what a
    /// transaction may do (§4.9.5), as it holds what created the child.
    pub fn join_rule(&mut self, facility: Oop, restricts: bool) {
        self.rules.push((facility, restricts));
        if restricts {
            self.kind = ProcessKind::Rule;
        }
    }

    /// Whether the running code belongs to a write-once rule, so that an operation a transaction
    /// refuses is refused to it outside a transaction too (§4.9.5). Not every activation above a
    /// rule's extent belongs to the rule: a handler block and a `handles:` test run for the
    /// `on:do:` that established the handler, and an `afterCommit:` block runs after the
    /// transaction. Constant time for a process of another kind.
    pub fn rule_restricts(&self) -> bool {
        self.kind == ProcessKind::Rule && self.walk_rules(&mut |_| true)
    }

    /// Visits the write-once facilities whose rules are being evaluated in the process, those its
    /// creator handed it included, each with whether the rule holds the running code to what a
    /// transaction may do ([`rule_restricts`](Self::rule_restricts)): what a structured child
    /// inherits. The child is part of every one of the evaluations, whatever code creates it, also a
    /// handler block or a `handles:` test that is not the rule's (§4.9.4: "the structured descendants
    /// that the evaluating process creates during the evaluation are part of it").
    pub fn rules_in_progress(&self, visit: &mut dyn FnMut(Oop, bool)) {
        let mut restricting = Vec::new();
        self.walk_rules(&mut |facility| {
            restricting.push(facility);
            false
        });
        for frame in self.frames.iter().rev() {
            if let FrameKind::Native(NativeKind::RuleExtent {
                facility,
                scope: RuleScope::WriteOnce,
                ..
            }) = frame.kind
            {
                visit(facility, restricting.contains(&facility));
            }
        }
        for &(facility, _) in &self.rules {
            visit(facility, restricting.contains(&facility));
        }
    }

    /// Walks from the running activation outwards along the activations it belongs to, and
    /// answers whether `stop` answered true for a write-once rule among them. At the bottom come
    /// the evaluations the process was created in, but for those that did not hold its creator.
    fn walk_rules(&self, stop: &mut dyn FnMut(Oop) -> bool) -> bool {
        let mut i = self.frames.len();
        while i > 0 {
            i -= 1;
            let FrameKind::Native(kind) = self.frames[i].kind else {
                continue;
            };
            match kind {
                NativeKind::RuleExtent {
                    facility,
                    scope: RuleScope::WriteOnce,
                    ..
                } if stop(facility) => return true,
                NativeKind::RuleExtent {
                    scope: RuleScope::Deferred,
                    ..
                }
                | NativeKind::AtomicBoundary {
                    phase: AtomicPhase::Committed { .. },
                } => return false,
                NativeKind::HandlerRun { handler, .. } => {
                    i = self.live_index(handler).unwrap_or(i);
                }
                NativeKind::HandlerSearch { cursor, .. } => i = i.min(cursor as usize),
                _ => {}
            }
        }
        (self.rules.iter()).any(|&(facility, restricts)| restricts && stop(facility))
    }
}

#[cfg(test)]
mod tests {
    use mt_authority::{AuthorityContext, RegionId, SubdivisionId};

    use super::*;
    use crate::{FrameRef, RunsFor, SearchBy};

    fn process() -> Process {
        Process::new(
            7,
            Oop::NULL,
            AuthorityContext::new(7, RegionId(1), SubdivisionId(1)),
        )
    }

    fn facility(n: i64) -> Oop {
        Oop::small_integer(n).unwrap()
    }

    /// A native frame over a receiver, as a primitive pushes one.
    fn native(p: &mut Process, kind: NativeKind) -> FrameRef {
        p.stack.push(Oop::NULL);
        p.push_native(kind, Marker::None, 0);
        p.frame_ref(p.frames.len() - 1)
    }

    fn rule(p: &mut Process, n: i64, scope: RuleScope) {
        p.stack.push(Oop::NULL);
        p.begin_rule(facility(n), scope, 0);
    }

    #[test]
    fn the_kind_follows_the_extents_and_every_exit_restores_it() {
        let mut p = process();
        assert!(!p.evaluates(facility(2)) && !p.rule_restricts());
        native(&mut p, NativeKind::Level0Without);
        rule(&mut p, 2, RuleScope::WriteOnce);
        rule(&mut p, 3, RuleScope::WriteOnce);
        assert!(p.rule_restricts());
        p.pop_frame();
        assert_eq!(p.kind, ProcessKind::Rule);
        assert!(!p.evaluates(facility(3)));
        p.drop_frames_above(0);
        assert_eq!(p.kind, ProcessKind::Logical);
        assert!(!p.evaluates(facility(2)) && !p.rule_restricts());
    }

    #[test]
    fn a_handler_outside_the_rule_and_a_deferred_block_are_not_restricted() {
        let mut p = process();
        let outside = native(&mut p, NativeKind::Level0Without);
        rule(&mut p, 1, RuleScope::WriteOnce);
        let inside = native(&mut p, NativeKind::Level0Without);
        let run = |handler| NativeKind::HandlerRun {
            exception: Oop::NULL,
            handler,
            signal: RunsFor::PassedSignal,
        };
        native(&mut p, run(inside));
        assert!(p.rule_restricts());
        p.pop_frame();
        native(&mut p, run(outside));
        assert!(!p.rule_restricts());
        // The evaluation is in progress all the same: the rule may be resumed.
        assert!(p.evaluates(facility(1)));
        rule(&mut p, 2, RuleScope::WriteOnce);
        assert!(p.rule_restricts());
        rule(&mut p, 0, RuleScope::Deferred);
        assert!(!p.rule_restricts());
        // A child is part of both evaluations, and held to neither rule.
        let mut inherited = Vec::new();
        p.rules_in_progress(&mut |f, restricts| inherited.push((f, restricts)));
        assert_eq!(inherited, [(facility(2), false), (facility(1), false)]);
    }

    #[test]
    fn a_child_of_a_handler_or_a_selector_outside_the_rule_is_part_of_the_evaluation() {
        // §4.9.4: who creates the child does not matter. What holds its creator holds it (§4.9.5).
        let mut p = process();
        let outside = native(&mut p, NativeKind::Level0Without);
        rule(&mut p, 1, RuleScope::WriteOnce);
        let run = NativeKind::HandlerRun {
            exception: Oop::NULL,
            handler: outside,
            signal: RunsFor::PassedSignal,
        };
        let asks = |begun_by| NativeKind::HandlerSearch {
            exception: Oop::NULL,
            cursor: outside.index,
            begun_by,
            resumable: Some(true),
            asking: true,
        };
        for kind in [run, asks(SearchBy::Signal), asks(SearchBy::IsNested)] {
            native(&mut p, kind);
            assert!(!p.rule_restricts() && p.evaluates(facility(1)));
            let mut inherited = Vec::new();
            p.rules_in_progress(&mut |f, restricts| inherited.push((f, restricts)));
            assert_eq!(inherited, [(facility(1), false)]);
            p.pop_frame();
        }
        let mut child = process();
        child.join_rule(facility(1), false);
        assert!(child.evaluates(facility(1)) && !child.rule_restricts());
        assert_eq!(child.kind, ProcessKind::Logical);
        // It hands the evaluation on, also from within a rule of its own, which holds its children.
        rule(&mut child, 6, RuleScope::WriteOnce);
        let mut inherited = Vec::new();
        child.rules_in_progress(&mut |f, restricts| inherited.push((f, restricts)));
        assert_eq!(inherited, [(facility(6), true), (facility(1), false)]);
    }

    #[test]
    fn a_child_born_in_a_rule_belongs_to_it() {
        let mut p = process();
        p.join_rule(facility(4), true);
        assert!(p.rule_restricts() && p.evaluates(facility(4)));
        rule(&mut p, 5, RuleScope::WriteOnce);
        let mut inherited = Vec::new();
        p.rules_in_progress(&mut |f, restricts| inherited.push((f, restricts)));
        assert_eq!(inherited, [(facility(5), true), (facility(4), true)]);
        p.pop_frame();
        assert_eq!(p.kind, ProcessKind::Rule);
        p.empty();
        assert!(p.rules.is_empty());
    }
}
