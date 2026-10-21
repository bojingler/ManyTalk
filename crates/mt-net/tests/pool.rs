//! The asynchronous pool interface the scheduler will use (§27.1): submission ids,
//! completion delivery, the pending bound and shutdown behaviour.

use std::net::{Ipv4Addr, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mt_net::{Handle, NetErrorKind, Operation, OperationId, Outcome, ServicePool};

const PATIENT: Option<Duration> = Some(Duration::from_secs(5));

fn wait(pool: &ServicePool, id: OperationId) -> Result<Outcome, mt_net::NetError> {
    pool.completions()
        .wait_for(id, PATIENT)
        .expect("a completion within five seconds")
        .result
}

fn listen(pool: &ServicePool) -> (Handle, u16) {
    let id = pool
        .submit(Operation::Listen {
            addr: (Ipv4Addr::LOCALHOST, 0).into(),
        })
        .unwrap();
    match wait(pool, id) {
        Ok(Outcome::Listening { listener, port }) => (listener, port),
        other => panic!("unexpected {other:?}"),
    }
}

fn accept(pool: &ServicePool, listener: Handle) -> Handle {
    let id = pool
        .submit(Operation::Accept {
            listener,
            timeout: PATIENT,
        })
        .unwrap();
    match wait(pool, id) {
        Ok(Outcome::Accepted { connection, .. }) => connection,
        other => panic!("unexpected {other:?}"),
    }
}

fn until_in_flight(pool: &ServicePool) {
    let started = Instant::now();
    while pool.in_flight() == 0 || pool.pending() > 0 {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the pool never got busy"
        );
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn completions_carry_their_submission_ids() {
    let pool = ServicePool::new(2);
    assert_eq!(pool.thread_count(), 2);
    let slow = pool
        .submit(Operation::Sleep {
            duration: Duration::from_millis(120),
        })
        .unwrap();
    let fast = pool.submit(Operation::MonotonicMillis).unwrap();
    assert_ne!(slow, fast);
    assert!(matches!(wait(&pool, fast), Ok(Outcome::MonotonicMillis(_))));
    assert_eq!(wait(&pool, slow), Ok(Outcome::Slept));
    assert!(pool.completions().is_empty());

    let entropy = pool.submit(Operation::Entropy { count: 8 }).unwrap();
    match wait(&pool, entropy) {
        Ok(Outcome::Entropy(bytes)) => assert_eq!(bytes.len(), 8),
        other => panic!("unexpected {other:?}"),
    }
    let wall = pool.submit(Operation::WallMillis).unwrap();
    assert!(matches!(wait(&pool, wall), Ok(Outcome::WallMillis(millis)) if millis > 0));
}

#[test]
fn the_pending_bound_is_enforced() {
    let pool = ServicePool::with_limits(1, 1);
    assert_eq!(pool.thread_count(), 1);
    let busy = pool
        .submit(Operation::Sleep {
            duration: Duration::from_millis(250),
        })
        .unwrap();
    until_in_flight(&pool);
    let queued = pool.submit(Operation::MonotonicMillis).unwrap();
    let refused = pool.submit(Operation::MonotonicMillis).unwrap_err();
    assert_eq!(refused.kind, NetErrorKind::QueueFull);
    assert_eq!(pool.pending(), 1);
    assert_eq!(wait(&pool, busy), Ok(Outcome::Slept));
    assert!(matches!(
        wait(&pool, queued),
        Ok(Outcome::MonotonicMillis(_))
    ));
    assert_eq!(pool.pending(), 0);
}

#[test]
fn shutdown_wakes_blocked_operations_and_fails_pending_ones() {
    let pool = ServicePool::new(1);
    let (listener, port) = listen(&pool);
    let client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let connection = accept(&pool, listener);
    let blocked = pool
        .submit(Operation::Read {
            connection,
            max: 16,
            timeout: None,
        })
        .unwrap();
    until_in_flight(&pool);
    let pending = pool.submit(Operation::MonotonicMillis).unwrap();

    let started = Instant::now();
    pool.shutdown();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(pool.is_shut_down());

    let blocked_result = pool.completions().take(blocked).unwrap().result;
    assert!(
        matches!(
            &blocked_result,
            Err(error) if matches!(error.kind, NetErrorKind::PoolShutDown | NetErrorKind::InvalidHandle)
        ) || matches!(&blocked_result, Ok(Outcome::Data(data)) if data.is_empty()),
        "unexpected {blocked_result:?}"
    );
    assert_eq!(
        pool.completions()
            .take(pending)
            .unwrap()
            .result
            .unwrap_err()
            .kind,
        NetErrorKind::PoolShutDown
    );
    assert_eq!(
        pool.submit(Operation::WallMillis).unwrap_err().kind,
        NetErrorKind::PoolShutDown
    );
    pool.shutdown();
    drop(client);
}

#[test]
fn shutdown_tells_the_waker_of_the_submitted_operations_alone() {
    // ADR-011 notes "WS-K6": a pending operation the shutdown fails is told as its submission
    // asked, so one its submitter waits for itself reaches the waiters but not the waker.
    let pool = ServicePool::new(1);
    let woken = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&woken);
    pool.completions()
        .set_waker(Box::new(move |id| seen.lock().unwrap().push(id)));
    // Long enough that only the shutdown ends it.
    let busy = pool
        .submit(Operation::Sleep {
            duration: Duration::from_secs(30),
        })
        .unwrap();
    until_in_flight(&pool);
    let waited = pool
        .submit_without_waker(Operation::MonotonicMillis)
        .unwrap();
    let parked = pool.submit(Operation::MonotonicMillis).unwrap();
    pool.shutdown();
    assert_eq!(
        pool.completions()
            .take(busy)
            .unwrap()
            .result
            .unwrap_err()
            .kind,
        NetErrorKind::PoolShutDown
    );
    for id in [waited, parked] {
        // Failed by the shutdown, or performed by the thread should it have taken the operation
        // between the stop and the drain: either way told as it was submitted.
        let result = pool.completions().take(id).unwrap().result;
        assert!(
            matches!(&result, Err(error) if error.kind == NetErrorKind::PoolShutDown)
                || matches!(result, Ok(Outcome::MonotonicMillis(_))),
            "unexpected {result:?}"
        );
    }
    let mut woken = woken.lock().unwrap().clone();
    woken.sort();
    assert_eq!(woken, vec![busy, parked]);
}

#[test]
fn closing_a_listener_interrupts_its_accept() {
    let pool = ServicePool::new(2);
    let (listener, _) = listen(&pool);
    let accepting = pool
        .submit(Operation::Accept {
            listener,
            timeout: None,
        })
        .unwrap();
    until_in_flight(&pool);
    let closing = pool.submit(Operation::Close { handle: listener }).unwrap();
    assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    assert_eq!(
        wait(&pool, accepting).unwrap_err().kind,
        NetErrorKind::InvalidHandle
    );
}

#[test]
fn closing_a_connection_interrupts_its_read() {
    let pool = ServicePool::new(2);
    let (listener, port) = listen(&pool);
    let client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let connection = accept(&pool, listener);
    let reading = pool
        .submit(Operation::Read {
            connection,
            max: 16,
            timeout: None,
        })
        .unwrap();
    until_in_flight(&pool);
    let closing = pool
        .submit(Operation::Close { handle: connection })
        .unwrap();
    assert_eq!(wait(&pool, closing), Ok(Outcome::Closed));
    let result = wait(&pool, reading);
    assert!(
        matches!(&result, Err(error) if error.kind == NetErrorKind::InvalidHandle)
            || matches!(&result, Ok(Outcome::Data(data)) if data.is_empty()),
        "unexpected {result:?}"
    );
    drop(client);
}

#[test]
fn dropping_a_pool_with_a_blocked_accept_returns_promptly() {
    let pool = ServicePool::new(1);
    let (listener, _) = listen(&pool);
    pool.submit(Operation::Accept {
        listener,
        timeout: None,
    })
    .unwrap();
    until_in_flight(&pool);
    let started = Instant::now();
    drop(pool);
    assert!(started.elapsed() < Duration::from_secs(2));
}
