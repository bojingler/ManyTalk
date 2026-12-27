//! How deep source text may nest, and the stack that deep nesting is read and compiled on.
//!
//! The parser descends once for each level that a source nests — a parenthesis, a block, a literal
//! array —, and every walk over a tree descends once for each level of the tree, which a chain of
//! messages makes as high as it is long: `a , b , c , …` is a send to a send to a send. How many
//! levels there are is the source's choice, how much native stack the thread has is not, and a stack
//! that overflows ends the whole system, not the process that asked. So the parser counts:
//!
//! - Up to [`ORDINARY_LEVELS`] are read, compiled and dropped on the stack the caller has. That is
//!   every method that a person writes.
//! - A source that nests deeper is read again from its start on a thread with a stack of its own
//!   ([`on_own_stack`]), and what walks its tree afterwards does so there too ([`for_levels`]; the
//!   nodes keep their height in `levels`).
//! - More than [`MOST_LEVELS`], or more than [`MOST_BLOCKS`] blocks one in another, is an error of the
//!   source as any other. Both are more than the main thread's 8 MiB held before the bound was there.
//!
//! The own stack is large enough for [`MOST_LEVELS`] of the walk that needs the most for a level; the
//! tests of `mt-compiler` hold every walk to it (`tests/nesting.rs`). It is reserved, not used: a
//! system gives a thread memory for the part of its stack that it touches.
//!
//! The thread is a plain one. It holds nothing of a heap, no process and no authority, and whoever
//! started it waits for it.

use std::cell::Cell;
use std::fmt;
use std::sync::{Mutex, PoisonError};

/// The levels that are read and compiled on whatever stack the caller has.
pub const ORDINARY_LEVELS: u32 = 64;

/// The most levels that source text may nest.
pub const MOST_LEVELS: u32 = 1 << 15;

/// The most blocks that may nest one in another. They have a bound of their own because a block's
/// manifest names what the blocks nested in it use of the scopes around it: the size of all the
/// manifests grows with the square of the depth.
pub const MOST_BLOCKS: u32 = 1 << 12;

/// The most levels that arrays and dictionaries may nest in the header of a Tonel file, which is data
/// and is read on any stack. The keys that mean something take four at most.
pub const MOST_HEADER_LEVELS: u32 = 256;

/// The size of the own stack. Without optimisation a level takes several times as much.
#[doc(hidden)]
pub const OWN_STACK: usize = if cfg!(debug_assertions) {
    1 << 30
} else {
    256 << 20
};

thread_local! {
    static ON_OWN_STACK: Cell<bool> = const { Cell::new(false) };
    static NO_STACKS: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work` as if the system gave this thread no other one ([`NoStack`]), for the tests of what
/// is said then.
#[doc(hidden)]
pub fn without_stacks<T>(work: impl FnOnce() -> T) -> T {
    NO_STACKS.set(true);
    let answer = work();
    NO_STACKS.set(false);
    answer
}

/// The most levels that a tree may have which is made or walked on the calling thread.
pub fn levels_here() -> u32 {
    if ON_OWN_STACK.get() {
        MOST_LEVELS
    } else {
        ORDINARY_LEVELS
    }
}

/// The system gave no thread with a stack of its own: it has no more threads, or no more address
/// space. Whoever walks a tree says so; an empty answer would look like one that was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoStack;

impl fmt::Display for NoStack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the system gives no thread with a stack for a source that nests this deep")
    }
}

impl std::error::Error for NoStack {}

/// Runs `work` on a thread with a stack for [`MOST_LEVELS`] and answers what it answers; on such a
/// thread already, `work` runs at once. One at a time does so, the others wait their turn, so that
/// several workers with deep sources do not use several such stacks.
pub fn on_own_stack<T: Send>(work: impl FnOnce() -> T + Send) -> Result<T, NoStack> {
    on_stack_of(OWN_STACK, work)
}

/// [`on_own_stack`] with a stack of `bytes`: the tests take less than [`OWN_STACK`], and so show
/// that something is left of it.
#[doc(hidden)]
pub fn on_stack_of<T: Send>(bytes: usize, work: impl FnOnce() -> T + Send) -> Result<T, NoStack> {
    static TURN: Mutex<()> = Mutex::new(());
    if ON_OWN_STACK.get() {
        return Ok(work());
    }
    if NO_STACKS.get() {
        return Err(NoStack);
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .name("nested source".to_string())
            .stack_size(bytes)
            .spawn_scoped(scope, || {
                ON_OWN_STACK.set(true);
                work()
            })
            .map_err(|_| NoStack)?;
        Ok(thread
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })
}

/// Runs `work`, which walks a tree of `levels` levels: here if the calling thread's stack is one for
/// them, else [`on_own_stack`].
pub fn for_levels<T: Send>(levels: u32, work: impl FnOnce() -> T + Send) -> Result<T, NoStack> {
    if levels <= levels_here() {
        Ok(work())
    } else {
        on_own_stack(work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::current;

    #[test]
    fn work_goes_to_a_thread_of_its_own_only_where_the_tree_asks_for_it() {
        let here = current().id();
        assert_eq!(for_levels(ORDINARY_LEVELS, || current().id()), Ok(here));
        let there = for_levels(ORDINARY_LEVELS + 1, || {
            // Once there, everything stays there.
            assert_eq!(levels_here(), MOST_LEVELS);
            let there = current().id();
            assert_eq!(on_own_stack(|| current().id()), Ok(there));
            there
        });
        assert_ne!(there, Ok(here));
        assert_eq!(levels_here(), ORDINARY_LEVELS);
    }

    /// A panic of the work is the caller's, and the next one has its turn.
    #[test]
    fn a_panic_comes_back() {
        let caught = std::panic::catch_unwind(|| on_own_stack(|| panic!("within")));
        let payload = caught.expect_err("a panic");
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"within"));
        assert_eq!(on_own_stack(|| 7), Ok(7));
    }

    /// A thread that the system does not give is an answer.
    #[cfg(unix)]
    #[test]
    fn no_stack_is_an_answer() {
        assert_eq!(on_stack_of(1 << 60, || 7), Err(NoStack));
        assert_eq!(on_own_stack(|| 7), Ok(7));
    }
}
