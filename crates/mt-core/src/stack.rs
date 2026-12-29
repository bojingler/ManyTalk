//! The stack type of a process's two stacks (ADR-036 B.10; ADR-003's amendment of slice WS-J1a):
//! `Process.stack`, the value stack of operands and temporaries, and `Process.frames`, the frame
//! records, both a [`Stack`] — a growable array like `Vec`, whose header is `#[repr(C)]` (the
//! first element's address, the length, the capacity) so that compiled code (`mt-jit`) can be
//! lent its raw parts: it reads the base, writes elements within the capacity and writes the
//! length back before it hands control to Rust again.
//!
//! **Why not `Vec`.** A `Vec`'s layout is private: compiled code could neither find its elements
//! nor set its length. The spike of ADR-036 E lent a `Vec`'s parts and set the length back with
//! `Vec::set_len` after every exit, the `unsafe` in the JIT's crate; B.10 gives the stacks a type
//! with a defined header instead, in this crate, which ADR-007 lets opt into `unsafe`.
//!
//! **How.** Below [`MAPPED_BYTES`] the storage is a `Vec<T>`'s, taken apart into its parts and put together
//! again whenever it grows or is dropped (`Vec::from_raw_parts` of parts a `Vec` gave), so that the
//! allocation, the growth policy and the release are the standard library's. From there on it is a mapping
//! of the system's own (`mt_platform::Mapping`), on macOS and Linux: macOS's allocator keeps a freed large
//! block for the next one that fits it, and a deep recursion, whose stack passes through many sizes, left
//! all of them behind. Where the system refuses a mapping, and on other systems, the allocator has it all.
//! A stack notes which of the two its storage is, one function makes a mapping (`mapping`), and the drop
//! gives it back. Elements are `Copy` (an `Oop`, a `Frame`): shortening drops nothing and any element below
//! the length was written as a valid value.
//!
//! The safe operations are those the interpreter used on `Vec` — `push`, `pop`, `truncate`,
//! `clear`, `reserve`, `extend_from_slice`, `insert`, `remove` — and the slice's through
//! [`Deref`](std::ops::Deref), so that indexing, iteration, `last` and `len` read as before.
//!
//! **A large stack** (ADR-003's amendment "the bound of a process's stacks"). A push cannot refuse, and
//! nothing is asked at one. A stack whose storage has passed [`LARGE_BYTES`] therefore gets its room ahead,
//! where a refusal can still become an error of the process: [`Stack::try_reserve_total`], once for each
//! quantum. A quantum that needs more all the same grows the stack by a part of its length, not to the
//! double (a mapping to four times its length, since pages that are not used cost nothing), and raises the
//! [growth alarm](growth_alarmed), which ends it.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use mt_platform::Mapping;

use crate::no_alloc;

/// The bytes of storage past which a stack is large ([`Stack::is_large`]).
pub const LARGE_BYTES: usize = 1 << 20;

/// The bytes of storage from which on a stack takes it from the system itself. Below that a stack doubles,
/// so that the allocator keeps less than this of the way of one stack. This crate's own tests take a page,
/// so that all of them go both ways.
pub const MAPPED_BYTES: usize = if cfg!(test) { 4 << 10 } else { LARGE_BYTES };

thread_local! {
    /// The word and the bits that a large stack's growth on this thread sets, null outside
    /// [`growth_alarmed`].
    static ALARM: Cell<(*const AtomicU32, u32)> = const { Cell::new((std::ptr::null(), 0)) };
}

/// Runs `run` with the growth alarm set to `bits` of `word`: when a large stack grows in a push on this
/// thread meanwhile, the bits are set in the word. The caller polls the word and clears the bits.
pub fn growth_alarmed<R>(word: &AtomicU32, bits: u32, run: impl FnOnce() -> R) -> R {
    /// Gives the alarm back as it was, after a panic too.
    struct Before((*const AtomicU32, u32));
    impl Drop for Before {
        fn drop(&mut self) {
            ALARM.set(self.0);
        }
    }
    let _before = Before(ALARM.replace((word, bits)));
    run()
}

/// Raises the alarm of this thread, if one is set.
fn raise_growth_alarm() {
    let (word, bits) = ALARM.get();
    if !word.is_null() {
        // SAFETY: the pointer is not null, so this thread is inside `growth_alarmed`, whose borrow of
        // the word lasts until it has put the former alarm back.
        unsafe { &*word }.fetch_or(bits, Ordering::Relaxed);
    }
}

/// A growable stack of `Copy` elements with a `#[repr(C)]` header: the first element's address,
/// the length and the capacity, in that order ([`Stack::BASE_OFFSET`], [`Stack::LEN_OFFSET`],
/// [`Stack::CAP_OFFSET`]), and then what compiled code has no use for. The storage is the stack's own (the
/// module's documentation).
///
/// # The contract of the lent parts (ADR-036 B.10)
///
/// Whoever writes through the raw parts ([`Stack::as_mut_ptr`] and the header's address) keeps
/// the type's invariants: `len <= cap`, every element below `len` initialised with a valid `T`,
/// the base and the capacity unchanged (only this type grows the storage). Compiled code writes
/// elements below the capacity and the length, and nothing else, while Rust holds no borrow of
/// the stack.
#[repr(C)]
pub struct Stack<T: Copy> {
    /// The first element's address (a dangling, aligned address while the capacity is 0).
    base: NonNull<T>,
    /// The elements in use.
    len: usize,
    /// The elements the storage holds.
    cap: usize,
    /// A word of the owner's, which stays when the storage changes: the frames' generation counter, which
    /// compiled code counts up.
    word: u64,
    /// Whether the storage is a mapping of the system's, and not a `Vec<T>`'s allocation.
    mapped: bool,
}

// SAFETY: the stack owns its storage as a `Vec<T>` does, of either kind; it may move to another thread
// whenever its elements may.
unsafe impl<T: Copy + Send> Send for Stack<T> {}
// SAFETY: shared borrows lend `&[T]` alone, as a `Vec<T>`'s do.
unsafe impl<T: Copy + Sync> Sync for Stack<T> {}

impl<T: Copy> Stack<T> {
    /// The header's offset of the first element's address (compiled code reads it).
    pub const BASE_OFFSET: usize = std::mem::offset_of!(Stack<T>, base);
    /// The header's offset of the length (compiled code writes it back at every exit).
    pub const LEN_OFFSET: usize = std::mem::offset_of!(Stack<T>, len);
    /// The header's offset of the capacity.
    pub const CAP_OFFSET: usize = std::mem::offset_of!(Stack<T>, cap);
    /// The offset of the owner's word, behind the header (compiled code reads and writes the frames').
    pub const WORD_OFFSET: usize = std::mem::offset_of!(Stack<T>, word);
    /// The elements that [`LARGE_BYTES`] hold.
    const LARGE: usize = LARGE_BYTES / std::mem::size_of::<T>();

    /// An empty stack, allocating nothing.
    pub const fn new() -> Stack<T> {
        const {
            assert!(
                std::mem::size_of::<T>() != 0,
                "no stack of zero-sized elements"
            )
        };
        Stack {
            base: NonNull::dangling(),
            len: 0,
            cap: 0,
            word: 0,
            mapped: false,
        }
    }

    /// An empty stack with room for `capacity` elements.
    pub fn with_capacity(capacity: usize) -> Stack<T> {
        Stack::storage(capacity).unwrap_or_else(|| Stack::<T>::refused(capacity))
    }

    /// Whether storage for `cap` elements is to be a mapping of the system's. The pages of one take memory
    /// only once they are written.
    #[inline]
    pub const fn maps(cap: usize) -> bool {
        Mapping::FROM_SYSTEM && cap.saturating_mul(std::mem::size_of::<T>()) >= MAPPED_BYTES
    }

    /// The words of a mapping for `cap` elements.
    const fn words(cap: usize) -> usize {
        cap.saturating_mul(std::mem::size_of::<T>())
            .div_ceil(std::mem::size_of::<AtomicU64>())
    }

    /// An empty stack with a mapping for `cap` elements, `None` where there is to be none
    /// ([`maps`](Self::maps)) or the system refuses it.
    fn mapping(cap: usize) -> Option<Stack<T>> {
        const {
            assert!(
                std::mem::align_of::<T>() <= std::mem::align_of::<AtomicU64>(),
                "a mapping lends words"
            )
        };
        if !Self::maps(cap) || no_alloc::refuses_mapping(Self::words(cap).saturating_mul(8)) {
            return None;
        }
        let words = Mapping::new(Self::words(cap)).ok()?.into_raw();
        Some(Stack {
            base: words.cast::<T>(),
            len: 0,
            cap,
            word: 0,
            mapped: true,
        })
    }

    /// An empty stack with an allocation for `cap` elements, `None` where the allocator refuses it.
    fn allocation(cap: usize) -> Option<Stack<T>> {
        let mut v = Vec::new();
        v.try_reserve_exact(cap).ok()?;
        Some(Stack::from(v))
    }

    /// An empty stack whose storage holds `cap` elements: a mapping or, where there is none, an allocation.
    fn storage(cap: usize) -> Option<Stack<T>> {
        Self::mapping(cap).or_else(|| Self::allocation(cap))
    }

    /// Takes the storage back as the `Vec` it is, leaving the stack empty with no storage. For storage that
    /// is not mapped.
    fn take_vec(&mut self) -> Vec<T> {
        assert!(!self.mapped, "a mapping is no Vec's");
        let (base, len, cap) = (self.base, self.len, self.cap);
        self.base = NonNull::dangling();
        self.len = 0;
        self.cap = 0;
        if cap == 0 {
            return Vec::new();
        }
        // SAFETY: a capacity above 0 that is not mapped means `base` and `cap` are the parts of a `Vec<T>`
        // this stack took apart (`From<Vec<T>>`), with `len <= cap` initialised elements (the type's
        // invariant); the stack let go of them above, so the storage has one owner again.
        unsafe { Vec::from_raw_parts(base.as_ptr(), len, cap) }
    }

    /// Ends the program as a refused allocation of Rust's own memory does.
    #[cold]
    fn refused(cap: usize) -> ! {
        match std::alloc::Layout::array::<T>(cap) {
            Ok(layout) => std::alloc::handle_alloc_error(layout),
            Err(_) => panic!("capacity overflow"),
        }
    }

    /// Moves the elements to the storage of `new`, an empty stack, and gives the old one back at once.
    /// `false`, and nothing has changed, where there is no new one.
    fn move_to(&mut self, new: Option<Stack<T>>) -> bool {
        let Some(mut new) = new else {
            return false;
        };
        assert!(new.cap >= self.len, "no room for the elements");
        // SAFETY: the new storage holds `cap >= len` elements and is no other's; the first `len` elements of
        // the old one are initialised.
        unsafe { new.base.copy_from_nonoverlapping(self.base, self.len) };
        new.len = self.len;
        self.become_stack(new);
        true
    }

    /// Takes the storage and the elements of `new`, and gives its own storage back. The owner's word stays.
    fn become_stack(&mut self, mut new: Stack<T>) {
        new.word = self.word;
        *self = new;
    }

    /// Grows the storage to hold `additional` more elements than the length (`Vec::reserve`'s
    /// policy: at least double the capacity).
    ///
    /// A large stack grows here only where a quantum has needed more than the room it was given, and with
    /// the growth alarm: to a mapping of four times its length, whose pages cost nothing until they are
    /// used, or by an eighth of its length, or by exactly `additional` where the system refuses that.
    /// Nobody can be told of a refusal here, so one of the exact size ends the program, as every refused
    /// allocation of Rust's own memory does.
    #[cold]
    #[inline(never)]
    fn grow(&mut self, additional: usize) {
        let needed = self.len.saturating_add(additional);
        let grown = if needed <= Self::LARGE {
            let doubled = needed.max(self.cap.saturating_mul(2));
            if !self.mapped && !Self::maps(doubled) {
                let mut v = self.take_vec();
                v.reserve(additional);
                self.become_stack(Stack::from(v));
                return;
            }
            self.try_reserve_total(doubled)
        } else {
            raise_growth_alarm();
            let part = additional.max(self.len / 8).max(Self::LARGE / 8);
            self.try_map_total(needed.max(self.len.saturating_mul(4)))
                || self.try_reserve_total(self.len.saturating_add(part))
        };
        if !grown && !self.try_reserve_total(needed) {
            Self::refused(needed);
        }
    }

    /// Whether the storage has passed [`LARGE_BYTES`].
    #[inline(always)]
    pub fn is_large(&self) -> bool {
        self.cap > Self::LARGE
    }

    /// The bytes of the elements in use.
    pub fn bytes(&self) -> usize {
        self.len * std::mem::size_of::<T>()
    }

    /// Makes the storage hold `total` elements, exactly. `false`, and nothing has changed, where the
    /// system refuses it. The elements lie in the old storage and in the new one for a moment.
    #[must_use]
    pub fn try_reserve_total(&mut self, total: usize) -> bool {
        if total <= self.cap {
            return true;
        }
        if self.try_map_total(total) {
            return true;
        }
        if self.mapped {
            return self.move_to(Self::allocation(total));
        }
        let mut v = self.take_vec();
        let reserved = v.try_reserve_exact(total - v.len()).is_ok();
        self.become_stack(Stack::from(v));
        reserved
    }

    /// Makes the storage a mapping that holds `total` elements. `false`, and nothing has changed, where
    /// there is to be none ([`maps`](Self::maps)) or the system refuses it.
    #[must_use]
    pub fn try_map_total(&mut self, total: usize) -> bool {
        total >= self.len && self.move_to(Self::mapping(total))
    }

    /// Gives storage of a large stack back: twice the elements in use stay, or what [`LARGE_BYTES`] hold.
    /// Keeps the storage where the system refuses the smaller one.
    pub fn trim(&mut self) {
        let keep = (self.len * 2).max(Self::LARGE);
        if self.is_large() && keep < self.cap {
            self.move_to(Self::storage(keep));
        }
    }

    /// The elements in use.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the stack holds no element.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The elements the storage holds.
    #[inline(always)]
    pub fn capacity(&self) -> usize {
        self.cap
    }

    /// Whether the storage is a mapping, whose capacity says nothing about the memory it takes.
    pub fn is_mapped(&self) -> bool {
        self.mapped
    }

    /// The owner's word: 0 at first, and copied with the stack.
    #[inline(always)]
    pub fn word(&self) -> u64 {
        self.word
    }

    /// Sets the owner's word.
    #[inline(always)]
    pub fn set_word(&mut self, word: u64) {
        self.word = word;
    }

    /// Makes room for `additional` more elements than the length.
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        if self.cap - self.len < additional {
            self.grow(additional);
        }
    }

    /// Pushes `value`.
    #[inline(always)]
    pub fn push(&mut self, value: T) {
        if self.len == self.cap {
            self.grow(1);
        }
        // SAFETY: `len < cap` now, so the element at `len` lies in the storage; writing a `T`
        // there and counting it keeps every element below the length initialised.
        unsafe { self.base.as_ptr().add(self.len).write(value) };
        self.len += 1;
    }

    /// Pops the top element, `None` when empty.
    #[inline(always)]
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        // SAFETY: the element at the old `len - 1` is below the old length, so initialised; `T`
        // is `Copy`, so reading it out leaves nothing to drop.
        Some(unsafe { self.base.as_ptr().add(self.len).read() })
    }

    /// Shortens the stack to `len` elements; a longer `len` changes nothing.
    #[inline(always)]
    pub fn truncate(&mut self, len: usize) {
        if len < self.len {
            self.len = len;
        }
    }

    /// Empties the stack, keeping its storage.
    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Appends every element of `values`.
    pub fn extend_from_slice(&mut self, values: &[T]) {
        self.reserve(values.len());
        // SAFETY: the reserve made room for `values.len()` elements above the length; the source
        // is a borrowed slice, which cannot overlap storage this `&mut self` owns.
        unsafe {
            std::ptr::copy_nonoverlapping(
                values.as_ptr(),
                self.base.as_ptr().add(self.len),
                values.len(),
            );
        }
        self.len += values.len();
    }

    /// Inserts `value` at `index`, moving the elements above it up.
    ///
    /// # Panics
    ///
    /// Panics when `index > len`, as `Vec::insert` does.
    pub fn insert(&mut self, index: usize, value: T) {
        assert!(index <= self.len, "an insertion above the length");
        self.push(value);
        self[index..].rotate_right(1);
    }

    /// Removes and answers the element at `index`, moving the elements above it down.
    ///
    /// # Panics
    ///
    /// Panics when `index >= len`, as `Vec::remove` does.
    pub fn remove(&mut self, index: usize) -> T {
        let value = self[index];
        self.copy_within(index + 1.., index);
        self.len -= 1;
        value
    }

    /// The elements in use.
    #[inline(always)]
    pub fn as_slice(&self) -> &[T] {
        // SAFETY: `base` is aligned and non-null (dangling only while the capacity, and so the
        // length, is 0) and its first `len` elements are initialised, owned by `self`, which the
        // borrow keeps alive and unchanged.
        unsafe { std::slice::from_raw_parts(self.base.as_ptr(), self.len) }
    }

    /// The elements in use, mutably.
    #[inline(always)]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: as `as_slice`, and `&mut self` is the only borrow for the returned lifetime.
        unsafe { std::slice::from_raw_parts_mut(self.base.as_ptr(), self.len) }
    }

    /// The first element's address, for the lent parts (ADR-036 B.10; the type's contract). A
    /// raw pointer is safe to take; writing through it is the writer's `unsafe`.
    #[inline(always)]
    pub fn as_mut_ptr(&mut self) -> *mut T {
        self.base.as_ptr()
    }

    /// The elements as a fresh `Vec`.
    pub fn to_vec(&self) -> Vec<T> {
        self.as_slice().to_vec()
    }
}

impl<T: Copy> Drop for Stack<T> {
    fn drop(&mut self) {
        if !self.mapped {
            drop(self.take_vec());
            return;
        }
        let words =
            NonNull::slice_from_raw_parts(self.base.cast::<AtomicU64>(), Self::words(self.cap));
        // SAFETY: storage that is mapped was made in `mapping` alone, by a mapping of just as many words, and
        // its base and capacity never change; the stack ends here, and lent borrows of it cannot outlive it.
        drop(unsafe { Mapping::from_raw(words) });
    }
}

impl<T: Copy> From<Vec<T>> for Stack<T> {
    /// The `Vec`'s own storage, however large. It is a mapping once it has grown.
    fn from(v: Vec<T>) -> Stack<T> {
        let mut v = ManuallyDrop::new(v);
        let cap = v.capacity();
        if cap == 0 {
            return Stack::new();
        }
        Stack {
            base: NonNull::new(v.as_mut_ptr()).expect("a Vec's pointer is never null"),
            len: v.len(),
            cap,
            word: 0,
            mapped: false,
        }
    }
}

impl<T: Copy> Default for Stack<T> {
    fn default() -> Stack<T> {
        Stack::new()
    }
}

impl<T: Copy> Clone for Stack<T> {
    fn clone(&self) -> Stack<T> {
        let mut copy = Stack::with_capacity(self.len);
        copy.extend_from_slice(self);
        copy.word = self.word;
        copy
    }
}

impl<T: Copy + std::fmt::Debug> std::fmt::Debug for Stack<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl<T: Copy + PartialEq> PartialEq for Stack<T> {
    fn eq(&self, other: &Stack<T>) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Eq> Eq for Stack<T> {}

impl<T: Copy + PartialEq> PartialEq<Vec<T>> for Stack<T> {
    fn eq(&self, other: &Vec<T>) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + PartialEq> PartialEq<[T]> for Stack<T> {
    fn eq(&self, other: &[T]) -> bool {
        self.as_slice() == other
    }
}

impl<T: Copy + PartialEq> PartialEq<&[T]> for Stack<T> {
    fn eq(&self, other: &&[T]) -> bool {
        self.as_slice() == *other
    }
}

impl<T: Copy + PartialEq, const N: usize> PartialEq<[T; N]> for Stack<T> {
    fn eq(&self, other: &[T; N]) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy> std::ops::Deref for Stack<T> {
    type Target = [T];

    #[inline(always)]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: Copy> std::ops::DerefMut for Stack<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T: Copy> Extend<T> for Stack<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        let iter = iter.into_iter();
        self.reserve(iter.size_hint().0);
        for value in iter {
            self.push(value);
        }
    }
}

impl<'a, T: Copy + 'a> Extend<&'a T> for Stack<T> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
        self.extend(iter.into_iter().copied());
    }
}

impl<T: Copy> FromIterator<T> for Stack<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Stack<T> {
        Stack::from(iter.into_iter().collect::<Vec<T>>())
    }
}

impl<T: Copy> IntoIterator for Stack<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.to_vec().into_iter()
    }
}

impl<'a, T: Copy> IntoIterator for &'a Stack<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<'a, T: Copy> IntoIterator for &'a mut Stack<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_mut_slice().iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_begins_with_three_words_in_order() {
        assert_eq!(Stack::<u64>::BASE_OFFSET, 0);
        assert_eq!(Stack::<u64>::LEN_OFFSET, 8);
        assert_eq!(Stack::<u64>::CAP_OFFSET, 16);
        assert_eq!(Stack::<u64>::WORD_OFFSET, 24);
        assert_eq!(std::mem::size_of::<Stack<u64>>(), 40);
    }

    #[test]
    fn it_pushes_pops_and_grows_as_a_vec() {
        let mut s = Stack::new();
        let mut v = Vec::new();
        assert_eq!(s.capacity(), 0);
        for k in 0..1000u64 {
            s.push(k);
            v.push(k);
            assert!(s.len() <= s.capacity());
        }
        assert_eq!(&s[..], &v[..]);
        assert_eq!(s.pop(), Some(999));
        s.truncate(10);
        assert_eq!(s.len(), 10);
        assert_eq!(s.last(), Some(&9));
        s.truncate(20);
        assert_eq!(s.len(), 10, "a longer truncation changes nothing");
        s.extend_from_slice(&[7, 8]);
        s.extend([1u64, 2]);
        assert_eq!(&s[10..], &[7, 8, 1, 2]);
        s.insert(0, 42);
        assert_eq!(s[0], 42);
        assert_eq!(s.remove(0), 42);
        assert_eq!(s.remove(s.len() - 1), 2);
        assert_eq!(
            s.iter().copied().sum::<u64>(),
            (0..10).sum::<u64>() + 7 + 8 + 1
        );
        s.clear();
        assert!(s.is_empty());
        assert_eq!(s.pop(), None);
    }

    #[test]
    fn reserve_keeps_the_elements_and_makes_room() {
        let mut s: Stack<u32> = (0..5).collect();
        s.reserve(100);
        assert!(s.capacity() >= 105);
        assert_eq!(&s[..], &[0, 1, 2, 3, 4]);
        let cap = s.capacity();
        s.reserve(1);
        assert_eq!(s.capacity(), cap, "room enough: no growth");
    }

    #[test]
    fn clones_and_comparisons_are_by_elements() {
        let a: Stack<u8> = Stack::from(vec![1, 2, 3]);
        let b = a.clone();
        assert_eq!(a, b);
        assert_eq!(format!("{a:?}"), "[1, 2, 3]");
        let empty: Stack<u8> = Stack::default();
        assert_ne!(a, empty);
        let mut c = Stack::with_capacity(8);
        c.extend(a.iter());
        assert_eq!(c, a);
        for x in &mut c {
            *x += 1;
        }
        assert_eq!(c.to_vec(), vec![2, 3, 4]);
    }

    #[test]
    fn the_lent_parts_name_the_storage() {
        let mut s: Stack<u64> = Stack::with_capacity(4);
        s.push(5);
        let base = s.as_mut_ptr();
        assert_eq!(base as *const u64, s.as_ptr());
        let header = std::ptr::addr_of_mut!(s).cast::<u8>();
        // SAFETY: reads of the header's words at their documented offsets, while `s` lives.
        let (b, l, c) = unsafe {
            (
                header.add(Stack::<u64>::BASE_OFFSET).cast::<usize>().read(),
                header.add(Stack::<u64>::LEN_OFFSET).cast::<usize>().read(),
                header.add(Stack::<u64>::CAP_OFFSET).cast::<usize>().read(),
            )
        };
        assert_eq!((b, l, c), (base as usize, 1, s.capacity()));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_large_stack_grows_by_a_part_and_raises_the_alarm() {
        // Without mappings, as on Windows. The last lines are for them.
        let zone = no_alloc::UnmappedZone::enter();
        let word = AtomicU32::new(1);
        let large = Stack::<u64>::LARGE;
        let mut s = Stack::<u64>::new();
        growth_alarmed(&word, 4, || s.extend(0..large as u64));
        assert_eq!(
            word.load(Ordering::Relaxed),
            1,
            "a stack that is not large is silent"
        );
        assert!(!s.is_large());
        // Past the size it grows by an eighth and says so: to this word, and to none once outside.
        growth_alarmed(&word, 4, || s.push(7));
        assert_eq!(word.swap(1, Ordering::Relaxed), 5);
        assert!(
            s.is_large() && s.capacity() <= large + large / 8,
            "{}",
            s.capacity()
        );
        let cap = s.capacity();
        while s.len() <= cap {
            s.push(8);
        }
        assert_eq!(word.load(Ordering::Relaxed), 1);
        assert_eq!(
            (s[0], s[large - 1], s[large], s[cap]),
            (0, large as u64 - 1, 7, 8)
        );
        // Room that was made before raises nothing.
        assert!(s.try_reserve_total(4 * large));
        growth_alarmed(&word, 4, || {
            while s.len() < 4 * large {
                s.push(9);
            }
        });
        assert_eq!((word.load(Ordering::Relaxed), s.capacity()), (1, 4 * large));
        // An alarm inside another gives it back, after a panic too.
        let inner = AtomicU32::new(0);
        growth_alarmed(&word, 4, || {
            let panicked =
                std::panic::catch_unwind(|| growth_alarmed(&inner, 1, || panic!("inside")));
            assert!(panicked.is_err());
            s.push(10);
        });
        assert_eq!(
            (word.load(Ordering::Relaxed), inner.load(Ordering::Relaxed)),
            (5, 0)
        );
        drop(zone);
        word.store(1, Ordering::Relaxed);
        let mut s: Stack<u64> = (0..large as u64).collect();
        growth_alarmed(&word, 4, || s.push(7));
        assert_eq!((word.load(Ordering::Relaxed), s.len()), (5, large + 1));
        if Mapping::FROM_SYSTEM {
            assert_eq!((s.capacity(), s.mapped), (4 * large, true));
        }
    }

    #[test]
    fn a_refused_reservation_leaves_the_stack_as_it_was() {
        let mut s: Stack<u64> = Stack::from((0..1000).collect::<Vec<_>>());
        let cap = s.capacity();
        assert!(!s.try_reserve_total(usize::MAX / 16));
        assert_eq!((s.len(), s.capacity(), s[999]), (1000, cap, 999));
        assert!(s.try_reserve_total(cap));
    }

    #[test]
    fn the_storage_goes_from_the_allocator_to_the_system_and_back() {
        // An element of five words, which fills no page evenly, as a frame's do.
        type Wide = [u64; 5];
        let page = MAPPED_BYTES / std::mem::size_of::<Wide>();
        assert!(!Stack::<Wide>::maps(page));
        let mapped = Mapping::FROM_SYSTEM;
        assert_eq!(Stack::<Wide>::maps(page + 1), mapped);
        let whole = |s: &Stack<Wide>| s.iter().enumerate().all(|(i, w)| *w == [i as u64; 5]);
        let mut s = Stack::new();
        s.set_word(17);
        for i in 0..40 * page as u64 {
            s.push([i; 5]);
        }
        assert!(whole(&s) && s.len() == 40 * page && s.mapped == mapped);
        // Exactly the size at which it changes over, and one element on either side of it.
        for cap in [page - 1, page, page + 1, 3 * page] {
            s.truncate(page - 1);
            assert!(s.move_to(Stack::storage(cap)) && s.capacity() == cap && whole(&s));
            assert_eq!(s.mapped, mapped && cap > page);
        }
        assert!(s.move_to(Stack::storage(page)) && !s.mapped);
        assert!(s.try_reserve_total(page + 1) && s.mapped == mapped && whole(&s));
        // The owner's word has stayed all the while.
        assert_eq!((s.word(), s.clone().word()), (17, 17));
        let mut small = Stack::from(vec![1u8, 2]);
        small.set_word(18);
        assert!(small.try_reserve_total(100) && small.word() == 18);
        small.trim();
        small.clear();
        assert_eq!((small.word(), std::mem::take(&mut small).word()), (18, 18));
        assert_eq!(small.word(), 0);
        // Every other way in and out.
        let mut other = Stack::from(s.to_vec());
        std::mem::swap(&mut s, &mut other);
        let taken = std::mem::take(&mut s);
        assert_eq!((s.capacity(), &taken), (0, &other));
        let mut long = Stack::from((0..9 * page as u64).map(|i| [i; 5]).collect::<Vec<_>>());
        assert!(whole(&long) && !long.mapped && whole(&long.clone()));
        assert_eq!(long.clone().mapped, mapped);
        long.reserve(page);
        assert!(whole(&long) && long.mapped == mapped);
        assert_eq!(long.into_iter().count(), 9 * page);
        let mut kept: Stack<Wide> = Stack::with_capacity(5 * page);
        kept.extend_from_slice(&other);
        let last = kept.len();
        kept.insert(0, [9; 5]);
        assert_eq!((kept.remove(0), kept.len()), ([9; 5], last));
        assert!(kept == other);
        kept.clear();
        assert_eq!(kept.capacity(), 5 * page);
        // A refusal changes nothing, in a mapping, in an allocation and on the way from one to the other.
        kept.push([1; 5]);
        assert!(!kept.try_reserve_total(usize::MAX / 64));
        assert_eq!((kept.capacity(), kept.last()), (5 * page, Some(&[1; 5])));
        assert!(kept.move_to(Stack::storage(page)));
        assert!(!kept.try_reserve_total(usize::MAX / 64));
        assert_eq!((kept.capacity(), kept.last()), (page, Some(&[1; 5])));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn where_the_system_refuses_a_mapping_the_allocator_has_the_storage() {
        let mut s: Stack<u64> = (0..10_000).collect();
        s.reserve(20_000);
        assert_eq!(s.mapped, Mapping::FROM_SYSTEM);
        let zone = no_alloc::UnmappedZone::enter();
        // A mapping is left where it is until the stack must grow, and then the allocator is asked.
        assert!(!s.try_map_total(40_000) && s.mapped == Mapping::FROM_SYSTEM);
        for i in 10_000..300_000 {
            s.push(i);
        }
        assert!(!s.mapped && s.iter().copied().eq(0..300_000));
        s.truncate(100);
        s.trim();
        assert!(!s.mapped && s.iter().copied().eq(0..100) && !s.clone().mapped);
        drop(zone);
        for i in 100..300_000 {
            s.push(i);
        }
        assert_eq!(s.mapped, Mapping::FROM_SYSTEM);
        assert!(s.iter().copied().eq(0..300_000));
    }

    #[test]
    fn a_large_stack_gives_back_what_it_no_longer_uses() {
        let large = Stack::<u64>::LARGE;
        let mut s: Stack<u64> = Stack::from((0..8 * large as u64).collect::<Vec<_>>());
        s.truncate(large);
        s.trim();
        assert_eq!((s.len(), s.capacity()), (large, 2 * large));
        assert!(s.iter().copied().eq(0..large as u64));
        s.clear();
        s.trim();
        assert_eq!(s.capacity(), large);
        s.trim();
        assert_eq!(s.capacity(), large, "no large one any more");
    }
}
