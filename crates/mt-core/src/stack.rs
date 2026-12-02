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
//! **How.** The storage is always a `Vec<T>`'s, taken apart into its parts and put together again
//! whenever it grows or is dropped (`Vec::from_raw_parts` of parts a `Vec` gave), so that the
//! allocation, the growth policy and the release are the standard library's. Elements are `Copy`
//! (an `Oop`, a `Frame`): shortening drops nothing and any element below the length was written
//! as a valid value.
//!
//! The safe operations are those the interpreter used on `Vec` — `push`, `pop`, `truncate`,
//! `clear`, `reserve`, `extend_from_slice`, `insert`, `remove` — and the slice's through
//! [`Deref`](std::ops::Deref), so that indexing, iteration, `last` and `len` read as before.
#![allow(unsafe_code)]

use std::mem::ManuallyDrop;
use std::ptr::NonNull;

/// A growable stack of `Copy` elements with a `#[repr(C)]` header: the first element's address,
/// the length and the capacity, in that order ([`Stack::BASE_OFFSET`], [`Stack::LEN_OFFSET`],
/// [`Stack::CAP_OFFSET`]). The storage is the stack's own, a `Vec<T>`'s allocation.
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
}

// SAFETY: the stack owns its storage as a `Vec<T>` does; it may move to another thread whenever
// its elements may.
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
        }
    }

    /// An empty stack with room for `capacity` elements.
    pub fn with_capacity(capacity: usize) -> Stack<T> {
        Stack::from(Vec::with_capacity(capacity))
    }

    /// Takes the storage back as the `Vec` it is, leaving the stack empty with no storage.
    fn take_vec(&mut self) -> Vec<T> {
        let (base, len, cap) = (self.base, self.len, self.cap);
        self.base = NonNull::dangling();
        self.len = 0;
        self.cap = 0;
        if cap == 0 {
            return Vec::new();
        }
        // SAFETY: a capacity above 0 means `base` and `cap` are the parts of a `Vec<T>` this
        // stack took apart (`From<Vec<T>>`), with `len <= cap` initialised elements (the type's
        // invariant); the stack let go of them above, so the storage has one owner again.
        unsafe { Vec::from_raw_parts(base.as_ptr(), len, cap) }
    }

    /// Grows the storage to hold `additional` more elements than the length (`Vec::reserve`'s
    /// policy: at least double the capacity).
    #[cold]
    #[inline(never)]
    fn grow(&mut self, additional: usize) {
        let mut v = self.take_vec();
        v.reserve(additional);
        *self = Stack::from(v);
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
        let mut v = self.take_vec();
        v.insert(index, value);
        *self = Stack::from(v);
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
        drop(self.take_vec());
    }
}

impl<T: Copy> From<Vec<T>> for Stack<T> {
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
        Stack::from(self.to_vec())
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

    fn into_iter(mut self) -> Self::IntoIter {
        self.take_vec().into_iter()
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
    fn the_header_is_three_words_in_order() {
        assert_eq!(Stack::<u64>::BASE_OFFSET, 0);
        assert_eq!(Stack::<u64>::LEN_OFFSET, 8);
        assert_eq!(Stack::<u64>::CAP_OFFSET, 16);
        assert_eq!(std::mem::size_of::<Stack<u64>>(), 24);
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
}
