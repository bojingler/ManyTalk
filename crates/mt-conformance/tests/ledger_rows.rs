//! The `rust-harness` rows of the stage-2 plan (`docs/maintain/conformance.md` "Stage 2 plan"; ADR-011 I
//! "Rows the plan found ambiguous — decisions"): properties the image cannot observe in M2,
//! asserted against the admission ledger (`mt_ledger`) and the authority tables
//! (`mt_authority`) and reported through the `cargo test` adapter (`mt_conformance::results`)
//! as `mt-conformance::ledger_rows::<test>` when `MT_RESULTS` names a results file. The matrix
//! lists these names by hand (`conformance/matrix.toml`, rows F-34.3-030, F-34.3-033, C-6-004).
//!
//! Each test runs in a debug build with `mt_heap::guard` linked in: the ledger's settlement and
//! abandonment paths enter a `NoAllocZone`, so an allocation there panics the test (§27.6.8,
//! ADR-011 G requirement 5).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use mt_authority::{
    Access, AccessFault, AuthorityContext, AuthorityTables, Domain, EndpointId, UnitId,
};
use mt_conformance::RowTest;
use mt_core::{EndpointIdx, ErrorCategory, Oop, Pid, PoolId, Xorshift64Star};
use mt_ledger::{
    Capacities, ChildInit, EndpointInit, EndpointState, Ledger, Plan, Recipient, ResultMode,
    Settled,
};

const MODULE: &str = "ledger_rows";

/// A small ledger for one scenario.
fn ledger() -> Ledger {
    Ledger::new(Capacities {
        children: 8,
        endpoints: 8,
        ..Capacities::default()
    })
}

fn state_of(ledger: &Ledger, endpoint: EndpointIdx) -> EndpointState {
    ledger
        .with_endpoint(endpoint, |record| record.state())
        .expect("the endpoint record lives")
}

/// Escrow publication as the ledger sees it (§4.18.3 step 3): the record becomes `Ready` with
/// its root. Only a `Pending` endpoint becomes ready; a late publication finds another state and
/// routes the unit to managed discard instead (§4.20.2, [`late_publication`]).
fn publish(ledger: &Ledger, endpoint: EndpointIdx, root: Oop) -> bool {
    ledger
        .with_endpoint_mut(endpoint, |record| {
            let accepted = record
                .state
                .compare_exchange(
                    EndpointState::Pending as u8,
                    EndpointState::Ready as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok();
            if accepted {
                record.root = root;
            }
            accepted
        })
        .unwrap_or(false)
}

/// A producer's publication that arrives after the endpoint left `Pending` (§4.20.2 "If a valid
/// transfer result subsequently reaches publication"): the unit goes straight to managed
/// discard, the endpoint state is untouched, nothing becomes claimable.
fn late_publication(ledger: &Ledger, endpoint: EndpointIdx) -> EndpointState {
    let state = state_of(ledger, endpoint);
    assert_ne!(state, EndpointState::Pending, "not a late publication");
    ledger.note_discarded_unit();
    state
}

/// Claim acceptance against the endpoint state (§4.19.2 step 3, §4.20.5): one compare-exchange
/// `Ready → Claimed`; the recipient's authority is established only when it succeeds.
fn propose_claim(ledger: &Ledger, endpoint: EndpointIdx) -> bool {
    ledger
        .with_endpoint(endpoint, |record| {
            record
                .state
                .compare_exchange(
                    EndpointState::Ready as u8,
                    EndpointState::Claimed as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
        })
        .unwrap_or(false)
}

/// Abandonment acceptance of a `Ready` endpoint (§4.20.2): `Ready → Abandoned` and the escrowed
/// unit to managed discard, atomically with respect to the claim.
fn propose_abandon(ledger: &Ledger, endpoint: EndpointIdx) -> bool {
    let accepted = ledger
        .with_endpoint(endpoint, |record| {
            record
                .state
                .compare_exchange(
                    EndpointState::Ready as u8,
                    EndpointState::Abandoned as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
        })
        .unwrap_or(false);
    if accepted {
        ledger.note_discarded_unit();
    }
    accepted
}

fn spin(rounds: u64) {
    for _ in 0..rounds {
        std::hint::spin_loop();
        thread::yield_now();
    }
}

// conforms: F-34.3-030
// "claim racing with abandonment" (§34.3): claim and abandonment are ordered against the same
// endpoint state (§4.20.5). Both are proposed concurrently from two workers against one Ready
// endpoint, with the seed deciding how long each waits before proposing: exactly one accepts,
// the loser observes the terminal state, the unit is either the recipient's or discarded, never
// both. The in-image race arrives with actor turns (M3); the SUnit companion in
// Conformance-Transfer covers the two sequential orders (ADR-011 I).
#[test]
fn claim_racing_abandonment_accepts_exactly_one() {
    const SEEDS: u64 = 64;
    RowTest::new(MODULE, "claim_racing_abandonment_accepts_exactly_one").run_seeds(
        SEEDS,
        |seed| {
            let ledger = ledger();
            let mut reservation = ledger.reserve(Plan::ONE_ENDPOINT).unwrap();
            let endpoint = ledger.accept_endpoint(
                &mut reservation,
                EndpointInit {
                    recipient: Recipient::Process(Pid(7)),
                    handle: Oop::NULL,
                },
            );
            assert!(publish(&ledger, endpoint, Oop::small_integer(99).unwrap()));
            assert_eq!(ledger.counts().ready_endpoints, 1, "seed {seed}");

            let mut rng = Xorshift64Star::new(seed);
            let claim_delay = rng.next_below(48);
            let abandon_delay = rng.next_below(48);
            let (claimed, abandoned) = thread::scope(|scope| {
                let claimer = scope.spawn(|| {
                    spin(claim_delay);
                    propose_claim(&ledger, endpoint)
                });
                let abandoner = scope.spawn(|| {
                    spin(abandon_delay);
                    propose_abandon(&ledger, endpoint)
                });
                (claimer.join().unwrap(), abandoner.join().unwrap())
            });

            assert!(
                claimed ^ abandoned,
                "seed {seed}: claim accepted {claimed}, abandonment accepted {abandoned}; exactly one must"
            );
            let state = state_of(&ledger, endpoint);
            let counts = ledger.counts();
            assert_eq!(counts.ready_endpoints, 0, "seed {seed}");
            if claimed {
                assert_eq!(state, EndpointState::Claimed, "seed {seed}");
                assert_eq!(counts.discarded_units, 0, "seed {seed}: a claimed unit is never discarded");
                assert_eq!(counts.abandoned_endpoints, 0, "seed {seed}");
            } else {
                assert_eq!(state, EndpointState::Abandoned, "seed {seed}");
                assert_eq!(counts.discarded_units, 1, "seed {seed}: the abandoned unit is discarded once");
                assert_eq!(counts.abandoned_endpoints, 1, "seed {seed}");
            }
            // The loser, and any later proposal of either kind, changes nothing (§4.19.3,
            // §4.20.3: a claim finds Claimed/Abandoned, an abandonment of a claimed endpoint
            // is TransferStateError, of an abandoned one idempotent).
            assert!(!propose_claim(&ledger, endpoint), "seed {seed}");
            assert!(!propose_abandon(&ledger, endpoint), "seed {seed}");
            assert_eq!(state_of(&ledger, endpoint), state, "seed {seed}");
            assert_eq!(ledger.counts().discarded_units, counts.discarded_units, "seed {seed}");
        },
    );
}

// conforms: F-34.3-033
// "managed discard without authority revival through retained aliases" (§34.3; §4.20.1): after
// a unit is sent to managed discard its region's domain is Discarded, every retained alias into
// it fails the access barrier's slow path with OwnershipError before touching contents
// (`AuthorityTables::check`, ADR-011 E.3), and neither the former owner's context, the region's
// identity (`region_of_tag`, the descriptor's view) nor a fresh structural operation revives
// authority. In M2 no application code can hold such an alias (the producer's code ends before
// publication and the recipient never had access), so the row is this barrier assertion until
// borrows (stage 4) create a legal retained alias; the SUnit companion in Conformance-Transfer
// asserts the observable endpoint consequences (state #abandoned, claim delivering the
// abandoned condition). Both discard paths of the facility (WS-F2, ADR-011 round 2) are driven
// through the tables' own transitions: Process → Escrow → Discarded (`publish_escrow`, then
// `discard` for the abandonment of a Ready endpoint or the recipient's termination) and
// Process → Discarded (`discard` of a unit the producer still owned, offered to an endpoint that
// had already been abandoned, §4.20.2).
#[test]
fn managed_discard_revives_no_authority_through_retained_aliases() {
    RowTest::new(
        MODULE,
        "managed_discard_revives_no_authority_through_retained_aliases",
    )
    .run_seeds(1, |_| {
        let mut tables = AuthorityTables::new();
        let producer = 3;
        let recipient = 7;
        let endpoint = EndpointId(5);

        // The producer's home region and the unit it builds in a region of its own: before
        // publication the alias into the unit passes the slow path and the tag is a legal cache
        // entry for the producer.
        let home = tables.create_region(Domain::Process(producer));
        let home_sub = tables.region(home).unwrap().root_sub;
        let producer_ctx = AuthorityContext::new(producer, home, home_sub);
        let unit_region = tables.create_region(Domain::Process(producer));
        let unit_tag = tables.root_tag(unit_region);
        assert_eq!(tables.check(&producer_ctx, unit_tag, Access::Read), Ok(()));
        assert_eq!(tables.check(&producer_ctx, unit_tag, Access::Write), Ok(()));
        let unit = tables.seal(producer, unit_region).unwrap();
        assert!(tables.is_sealed(unit_tag));

        // Escrow publication (§4.18.3): the producer's authority is revoked and no application
        // execution reaches the escrowed contents through a retained producer alias.
        assert_eq!(
            tables.publish_escrow(unit_region, unit, producer, endpoint),
            Ok(())
        );
        assert_eq!(tables.region(unit_region).unwrap().domain, Domain::Escrow);
        assert_eq!(
            tables.check(&producer_ctx, unit_tag, Access::Read),
            Err(AccessFault::Ownership)
        );
        assert!(!tables.owns(producer, unit_region));

        // Managed discard of the escrowed unit (the recipient abandoned its Ready endpoint or
        // terminated, §4.20.2, §4.20.4): the region is Discarded, idempotently.
        assert_eq!(tables.discard(unit_region, unit), Ok(()));
        assert_eq!(
            tables.region(unit_region).unwrap().domain,
            Domain::Discarded
        );
        assert_eq!(
            tables.discard(unit_region, unit),
            Ok(()),
            "discard is idempotent"
        );

        // A retained producer alias into the discarded unit fails before touching contents, for
        // reads and writes alike; so does the recipient that abandoned it, and so does a process
        // that pretends the discarded region is its home.
        let recipient_home = tables.create_region(Domain::Process(recipient));
        let recipient_sub = tables.region(recipient_home).unwrap().root_sub;
        let recipient_ctx = AuthorityContext::new(recipient, recipient_home, recipient_sub);
        let unit_sub = tables.region(unit_region).unwrap().root_sub;
        let pretender_ctx = AuthorityContext::new(producer, unit_region, unit_sub);
        for (who, ctx) in [
            ("producer", &producer_ctx),
            ("recipient", &recipient_ctx),
            ("pretender", &pretender_ctx),
        ] {
            assert_eq!(
                tables.check(ctx, unit_tag, Access::Read),
                Err(AccessFault::Ownership),
                "{who} may not read a discarded unit"
            );
            assert_eq!(
                tables.check(ctx, unit_tag, Access::Write),
                Err(AccessFault::Ownership),
                "{who} may not write a discarded unit"
            );
        }

        // Identity survives (a descriptor still names the region), authority does not: nobody
        // owns the region, no structural operation, new seal or claim is accepted for anyone,
        // and the unit never returns to escrow.
        assert_eq!(tables.region_of_tag(unit_tag), Some(unit_region));
        assert!(!tables.owns(producer, unit_region));
        assert!(!tables.owns(recipient, unit_region));
        assert_eq!(
            tables.seal(producer, unit_region),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            tables.seal(recipient, unit_region),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            tables.claim_escrow(unit_region, unit, Domain::Process(recipient)),
            Err(ErrorCategory::TransferStateError),
            "a discarded unit is never claimable"
        );
        assert_eq!(
            tables.publish_escrow(unit_region, unit, producer, endpoint),
            Err(ErrorCategory::OwnershipError),
            "a discarded unit never re-enters escrow"
        );
        // The producer's home region is untouched: discard revokes authority over the discarded
        // unit only.
        assert_eq!(
            tables.check(&producer_ctx, tables.root_tag(home), Access::Write),
            Ok(())
        );

        // The second path (§4.20.2 "If a valid transfer result subsequently reaches
        // publication"): a unit the producer still owns is sent straight to managed discard when
        // its endpoint was abandoned first; the same verdicts hold, and a unit the producer has
        // not sealed cannot be discarded at all.
        let late = tables.create_region(Domain::Process(producer));
        let late_tag = tables.root_tag(late);
        assert_eq!(
            tables.discard(late, UnitId(u64::MAX)),
            Err(ErrorCategory::TransferStateError),
            "only a sealed unit is discarded"
        );
        let late_unit = tables.seal(producer, late).unwrap();
        assert_eq!(tables.check(&producer_ctx, late_tag, Access::Read), Ok(()));
        assert_eq!(tables.discard(late, late_unit), Ok(()));
        assert_eq!(tables.region(late).unwrap().domain, Domain::Discarded);
        assert_eq!(
            tables.check(&producer_ctx, late_tag, Access::Read),
            Err(AccessFault::Ownership)
        );
        assert!(!tables.owns(producer, late));
    });
}

// conforms: C-6-004
// "automatic abandonment of unreachable unclaimed endpoints" (Companion §6; §1.5, §4.20.4): a
// recipient creates a transfer-mode child, drops its receiver object and terminates. Termination
// bookkeeping abandons the endpoint record although no application reference to the receiver
// exists, without waiting for the producer; the producer's later publication finds Abandoned
// and routes the unit to managed discard; the producer settles Succeeded (never Failed) and the
// endpoint record is freed once terminal and settled (§4.20.4). Abandonment and settlement run
// inside the ledger's NoAllocZone: an allocation there panics in this debug test (§27.6.8).
// `RuntimeDiagnostics ledgerCounts` gives the row its in-image companion (ADR-011 I).
#[test]
fn unreachable_unclaimed_endpoint_is_abandoned_at_recipient_termination() {
    RowTest::new(
        MODULE,
        "unreachable_unclaimed_endpoint_is_abandoned_at_recipient_termination",
    )
    .run_seeds(1, |_| {
        assert!(
            mt_heap::guard::settlement_guard_enabled() || !cfg!(debug_assertions),
            "the debug build arms the settlement guard"
        );
        let ledger = ledger();
        let recipient = Pid(7);
        let producer_pid = Pid(8);
        let mut reservation = ledger
            .reserve(Plan {
                children: 1,
                endpoints: 1,
                ..Plan::default()
            })
            .unwrap();
        // The receiver object is dropped right after creation: the record's handle is the only
        // reference the runtime keeps (Oop::NULL stands for an unreachable handle here).
        let endpoint = ledger.accept_endpoint(
            &mut reservation,
            EndpointInit {
                recipient: Recipient::Process(recipient),
                handle: Oop::NULL,
            },
        );
        let producer = ledger.accept_child(
            &mut reservation,
            ChildInit {
                pid: producer_pid,
                handle: Oop::NULL,
                requested: Arc::new(AtomicBool::new(false)),
                hash: 0,
                id: None,
                pool: PoolId::DEFAULT,
                base_priority: 1,
                control_principal: recipient,
                origin: recipient,
                result_mode: ResultMode::Transfer(endpoint),
                parent: None,
                actor: None,
            },
        );
        ledger.with_endpoint_mut(endpoint, |record| record.producer = Some(producer));
        let before = ledger.counts();
        assert_eq!(
            (before.children, before.endpoints, before.pending_endpoints),
            (1, 1, 1)
        );

        // The recipient terminates while the producer is still running (Companion §1.5): the
        // endpoint is abandoned at once, reachability notwithstanding, and the producer is asked
        // to cancel (§4.20.4 with §4.20.2). It is not waited for: its record stays, and this one
        // publishes before it reaches a cancellation point.
        let mut woken = Vec::with_capacity(1);
        assert_eq!(
            ledger.abandon_endpoints_of(recipient, |_| false, |_, _| {}, |pid| woken.push(pid)),
            1
        );
        assert_eq!(woken, [producer_pid]);
        assert!(ledger.child(producer).unwrap().cancel_requested);
        assert_eq!(state_of(&ledger, endpoint), EndpointState::Abandoned);
        let after_termination = ledger.counts();
        assert_eq!(after_termination.pending_endpoints, 0);
        assert_eq!(after_termination.abandoned_endpoints, 1);
        assert_eq!(
            after_termination.endpoints, 1,
            "the bookkeeping is retained for the late offer (§4.20.4)"
        );
        assert_eq!(after_termination.children, 1);
        assert_eq!(
            ledger.abandon_endpoints_of(recipient, |_| false, |_, _| {}, |_| {}),
            0,
            "termination bookkeeping is idempotent"
        );
        assert!(ledger.child(producer).is_some());

        // The producer offers its result later: publication finds Abandoned, the unit goes to
        // managed discard and never becomes claimable; the record never passes through Ready.
        assert!(!publish(&ledger, endpoint, Oop::small_integer(5).unwrap()));
        assert_eq!(
            late_publication(&ledger, endpoint),
            EndpointState::Abandoned
        );
        assert_eq!(ledger.counts().ready_endpoints, 0);
        assert_eq!(ledger.counts().discarded_units, 1);
        assert!(
            !propose_claim(&ledger, endpoint),
            "nothing is claimable after abandonment"
        );

        // The producer settles Succeeded (its outcome is independent of the disposition) without
        // allocating; its waiters are none.
        let mut published = None;
        assert!(ledger.settle_child(
            producer,
            Settled::Succeeded(Oop::NULL),
            |handle, outcome, _| published = Some((handle, outcome.kind())),
            |waiters| assert!(waiters.is_empty()),
        ));
        assert_eq!(
            published,
            Some((Oop::NULL, mt_ledger::OutcomeKind::Succeeded))
        );
        assert!(
            ledger.child(producer).is_none(),
            "the child record is freed at settlement"
        );
        assert_eq!(ledger.counts().children, 0);

        // Terminal endpoint with a settled producer: the record is freed (§4.20.4) and the
        // footprint returns to the baseline but for the discarded-unit count.
        assert!(ledger.free_endpoint(endpoint));
        assert!(!ledger.free_endpoint(endpoint));
        let end = ledger.counts();
        assert_eq!(
            (end.children, end.endpoints, end.abandoned_endpoints),
            (0, 0, 0)
        );
        assert_eq!(end.discarded_units, 1);
        assert!(
            ledger.with_endpoint(endpoint, |_| ()).is_none(),
            "a stale index means terminal"
        );
    });
}
