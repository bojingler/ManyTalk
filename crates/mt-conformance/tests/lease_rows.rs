//! The Rust companion of X-27.6.10-05 (§27.6.10 row 5, "During nested lease return → complete
//! descendant-first return and consolidation without new bookkeeping allocation"; ADR-018 D.4,
//! M.1; WS-A8), reported through the `cargo test` adapter (`mt_conformance::results`) as
//! `mt-conformance::lease_rows::<test>` when `MT_RESULTS` names a results file. The row's corpus
//! test is a `fault-injection` one in `Conformance-Exhaustion`, over WS-F3.6's plans; this
//! companion drives the interpreter's own mandatory return (`Interpreter::return_all`, which
//! settlement calls) over a lease tree built through the acceptance API.
//!
//! The test runs in a debug build with `mt_heap::guard` linked in: the return enters a
//! `NoAllocZone`, so an allocation anywhere in it — a traversal stack, a list of the tree's
//! leases, a freed footprint's bookkeeping — panics the test (§27.6.8). With the
//! `fault-injection` feature a governor installed at `(DuringNestedLeaseReturn, Admission,
//! LeaseReturn)` must fire at the probe of each return step and change nothing.

use mt_authority::{
    Access, AllocationGrantRequest, AuthorityContext, Coverage, Delegation, Domain, GrantRequest,
    NAMED_SLOTS, RegionId, SubdivisionId,
};
use mt_conformance::RowTest;
use mt_core::{LeaseIdx, Oop, Pid, PoolId, ScopeIdx};
use mt_heap::{Heap, HeapConfig};
use mt_interp::Interpreter;
use mt_ledger::{GrantClass, Holder, LeaseKind, Plan, ScopeInit, ScopeKind, Topology};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const MODULE: &str = "lease_rows";

/// The structured operation whose invocations hold the leases: a parallel collection of five
/// positions owned by pid 1, its pid block starting at 10, so position `n` is pid `10 + n` — an
/// invocation's pid is read from its operation's scope record (`Ledger::invocation_pid`, WS-F3).
/// The test drives no member: the record only names the holders.
fn collection_of_five(interp: &Interpreter) -> ScopeIdx {
    let mut reservation = interp
        .ledger
        .reserve(Plan {
            scopes: 1,
            ..Plan::default()
        })
        .unwrap();
    interp.ledger.accept_scope(
        &mut reservation,
        ScopeInit {
            kind: ScopeKind::Collect,
            owner: Pid(1),
            origin: Pid(1),
            owner_actor: None,
            band: 1,
            pool: PoolId::DEFAULT,
            cancel: Arc::new(AtomicBool::new(false)),
            base_pid: Pid(10),
            topology: Topology::collection(5),
            credits: 0,
            endpoints: Vec::new(),
            handle: Oop::NULL,
            results: Oop::NULL,
            inputs: Oop::NULL,
            minimal_failure: Oop::NULL,
            minimal_cancellation: Oop::NULL,
            callable: Oop::NULL,
            bindings: Oop::NULL,
            receiver: Oop::NULL,
        },
    )
}

/// Accepts `requests` issued by `issuer` for the invocation holders `holders` (one each, in
/// order) and answers their leases: validation, reservation, the acceptance point, the records.
fn accept(
    interp: &Interpreter,
    issuer: &mut AuthorityContext,
    mut requests: Vec<AllocationGrantRequest>,
    holders: &[Holder],
) -> Vec<LeaseIdx> {
    interp
        .validate_allocations(issuer, &mut requests, &[])
        .expect("the allocation requests validate");
    let mut reservation = interp
        .ledger
        .reserve(Plan {
            leases: requests.len() as u32,
            ..Plan::default()
        })
        .unwrap();
    interp.reserve_allocations(&requests).unwrap();
    interp
        .install_plan(issuer, &mut [], &mut requests, &reservation)
        .expect("the plan is accepted");
    interp
        .accept_allocations(issuer, &requests, &mut reservation, |i| holders[i])
        .leases
        .into_iter()
        .map(|(lease, _)| lease)
        .collect()
}

/// The context of the process `pid` holding `leases` (its home region elsewhere).
fn holding(pid: u64, leases: &[LeaseIdx]) -> AuthorityContext {
    let mut ctx = AuthorityContext::new(pid, RegionId(u32::MAX - 1), SubdivisionId(u32::MAX - 1));
    ctx.leases = leases.to_vec();
    ctx
}

// conforms: X-27.6.10-05
// "During nested lease return → complete descendant-first return and consolidation without new
// bookkeeping allocation" (§27.6.10 row 5, §27.6.8: "returning a nested allocation lease requires
// no newly allocated traversal stack"). An owner's lease is redelegated twice — two
// children and a grandchild under one of them — and its holder describes two temporary
// footprints and lends one to a borrower, a child of the lease in the lease tree. The root
// holder's settlement returns the whole tree through `Interpreter::return_all` inside the
// settlement zone: every lease returns (the borrow and the deepest leases first: the ledger
// refuses to finish a lease while one lives beneath it), every temporary footprint is invalidated
// and freed, and every fresh subdivision consolidates into the region, whose owner reaches all
// of them while no former holder reaches any; nothing is relabelled or re-parented. With the
// fault-injection feature, the probe at each step of the nested return fires and changes nothing.
#[test]
fn nested_return_allocates_nothing() {
    // `run_seeds(1, ..)`: one deterministic scenario, repeated `MT_SOAK_SEEDS` times in a soak so
    // the stage-4 gate's `--require-soak` sees its `seeds_run`, as the ledger rows do (WS-D4).
    RowTest::new(MODULE, "nested_return_allocates_nothing").run_seeds(1, |_| {
        let heap = Heap::new(HeapConfig::default());
        let interp = Interpreter::new(&heap);
        let scope = collection_of_five(&interp);
        let invocation = |n: u32| Holder::Invocation(scope, n);
        let region = interp.authority.create_region(Domain::Process(1));
        let root = SubdivisionId(interp.authority.root_tag(region).0);
        let mut owner = AuthorityContext::new(1, region, root);
        // The tree: root (pid 10) → children (11, 12) → grandchild (13) under 11.
        let l1 = accept(
            &interp,
            &mut owner,
            vec![AllocationGrantRequest::into(Pid(10), region)],
            &[invocation(0)],
        )[0];
        let mut b = holding(10, &[l1]);
        let children = accept(
            &interp,
            &mut b,
            vec![
                AllocationGrantRequest::from_lease(Pid(11), l1),
                AllocationGrantRequest::from_lease(Pid(12), l1),
            ],
            &[invocation(1), invocation(2)],
        );
        let mut c = holding(11, &[children[0]]);
        let grandchild = accept(
            &interp,
            &mut c,
            vec![AllocationGrantRequest::from_lease(Pid(13), children[0])],
            &[invocation(3)],
        )[0];
        let fresh = |lease| {
            interp
                .authority
                .read()
                .allocation_lease(lease)
                .expect("a live lease")
                .fresh
        };
        let subdivisions = [
            fresh(l1),
            fresh(children[0]),
            fresh(children[1]),
            fresh(grandchild),
        ];
        // The root holder describes a range of a buffer and a named slot of a node in its fresh
        // storage and lends the range to a borrower (pid 14), a child of l1 in the lease tree.
        let (buffer, node) = (
            Oop::small_integer(900).unwrap(),
            Oop::small_integer(901).unwrap(),
        );
        let temporaries = {
            let mut tables = interp.authority.write();
            let mut ids = tables
                .establish_temporaries(
                    &b,
                    mt_authority::FreshHolder::Lease(l1),
                    buffer,
                    subdivisions[0].tag(),
                    0x90,
                    &[(0, 4)],
                )
                .unwrap();
            ids.extend(
                tables
                    .establish_temporaries(
                        &b,
                        mt_authority::FreshHolder::Lease(l1),
                        node,
                        subdivisions[0].tag(),
                        0x91,
                        &[(NAMED_SLOTS, 1)],
                    )
                    .unwrap(),
            );
            ids
        };
        let mut borrows = vec![GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint: temporaries[0],
            region: Some(region),
            coverage: Coverage::Range {
                target: buffer,
                hash: 0x90,
                first: 0,
                len: 4,
                layout: 0,
                sub: subdivisions[0],
            },
            holder: Pid(14),
            parent: None,
            manager: false,
        }];
        interp.validate_borrows(&b, &mut borrows).verdict.unwrap();
        let mut reservation = interp
            .ledger
            .reserve(Plan {
                leases: 1,
                ..Plan::default()
            })
            .unwrap();
        interp.reserve_borrows(&b, &borrows);
        interp
            .install_plan(&mut b, &mut borrows, &mut [], &reservation)
            .unwrap();
        let borrow = interp
            .accept_borrows(&b, &borrows, &mut reservation, |_| invocation(4))
            .leases[0]
            .0;
        drop(reservation);
        assert_eq!(interp.ledger.counts().leases, 5);
        assert_eq!(
            interp.ledger.lease(borrow).unwrap().parent,
            Some(l1),
            "the borrow lives beneath the allocation lease"
        );
        assert_eq!(interp.authority.read().temporary_footprint_count(), 2);
        for (i, &sub) in subdivisions.iter().enumerate() {
            assert!(
                interp
                    .authority
                    .read()
                    .verdict(&owner, sub.tag(), Access::Read)
                    .is_err(),
                "the owner is excluded from fresh storage {i} while the tree lives"
            );
        }
        #[cfg(feature = "fault-injection")]
        let governor = {
            let governor = std::sync::Arc::new(mt_ledger::CountingGovernor::for_operation(
                mt_core::InjectionPoint::DuringNestedLeaseReturn,
                mt_core::AllocationClass::Admission,
                mt_core::FaultOperation::LeaseReturn,
                1,
            ));
            mt_ledger::set_governor(Some(governor.clone()));
            governor
        };
        // The root holder's settlement: the mandatory return of everything it holds, nested
        // leases descendant-first, inside the settlement zone (`return_all` enters it).
        let returned = interp.return_all(invocation(0));
        #[cfg(feature = "fault-injection")]
        {
            mt_ledger::set_governor(None);
            assert!(
                governor.fired(),
                "the probe of a nested return step was reached"
            );
        }
        assert_eq!(
            returned, 5,
            "the root, both children, the grandchild and the borrow"
        );
        assert_eq!(interp.ledger.counts().leases, 0);
        assert!(!interp.ledger.has_leases());
        let tables = interp.authority.read();
        assert_eq!(tables.allocation_lease_count(), 0);
        assert_eq!(tables.temporary_footprint_count(), 0);
        for &id in &temporaries {
            assert!(!tables.footprint_is_valid(id), "invalidated with its lease");
            assert!(tables.footprint(id).is_none(), "and its record freed");
        }
        // Consolidation: the region's owner reaches every surviving subdivision, none of the
        // former holders does, and every subdivision hangs where its acceptance put it.
        for &sub in &subdivisions {
            assert!(tables.verdict(&owner, sub.tag(), Access::Write).is_ok());
            for pid in 10..15 {
                assert!(
                    tables
                        .verdict(&holding(pid, &[]), sub.tag(), Access::Read)
                        .is_err()
                );
            }
            assert_eq!(tables.region_of_tag(sub.tag()), Some(region));
        }
        assert_eq!(
            tables.subdivision(subdivisions[3].tag()).unwrap().parent,
            Some(subdivisions[1])
        );
        assert_eq!(
            tables.subdivision(subdivisions[1].tag()).unwrap().parent,
            Some(subdivisions[0])
        );
        assert_eq!(
            tables.subdivision(subdivisions[0].tag()).unwrap().parent,
            Some(root)
        );
        assert!(!tables.region_has_grants(region));
    });
}
