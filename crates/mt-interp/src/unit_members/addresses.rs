//! What a walk has seen: a set of objects with a bit for each word of the heap, in pages, of which there are only those
//! that an object of the set lies in. A walk through all that is held asks it for every reference, and most of
//! them lead to the page of the one before.

use std::cell::Cell;
use std::collections::{HashMap, TryReserveError};
use std::hash::BuildHasherDefault;

use mt_authority::IdHasher;
use mt_core::Oop;

/// The words of the heap that one page stands for: 32 KiB, and 512 bytes here.
const WORDS: u64 = 1 << 12;

/// A set of objects. A collection moves them, and then it has to be made again.
#[derive(Debug, Default)]
pub(crate) struct Addresses {
    pages: Vec<[u64; WORDS as usize / 64]>,
    /// Where the page of this number is.
    index: HashMap<u64, usize, BuildHasherDefault<IdHasher>>,
    /// The page that was asked for last.
    last: Cell<Option<(u64, usize)>>,
}

/// The number of the page of `oop`, the part of the page, and the bit there. An object begins with a word.
fn place(oop: Oop) -> (u64, usize, u64) {
    let word = oop.raw() >> 3;
    (word / WORDS, (word % WORDS / 64) as usize, 1 << (word % 64))
}

impl Addresses {
    #[inline]
    fn page(&self, number: u64) -> Option<usize> {
        if let Some((last, at)) = self.last.get()
            && last == number
        {
            return Some(at);
        }
        let at = *self.index.get(&number)?;
        self.last.set(Some((number, at)));
        Some(at)
    }

    #[inline]
    pub(crate) fn contains(&self, oop: Oop) -> bool {
        let (number, part, bit) = place(oop);
        (self.page(number)).is_some_and(|at| self.pages[at][part] & bit != 0)
    }

    /// Adds `oop` and answers whether it is new, or that there is no room.
    #[inline]
    pub(crate) fn try_insert(&mut self, oop: Oop) -> Result<bool, TryReserveError> {
        let (number, part, bit) = place(oop);
        let at = match self.page(number) {
            Some(at) => at,
            None => self.begin(number)?,
        };
        let new = self.pages[at][part] & bit == 0;
        self.pages[at][part] |= bit;
        Ok(new)
    }

    #[cold]
    fn begin(&mut self, number: u64) -> Result<usize, TryReserveError> {
        self.pages.try_reserve(1)?;
        self.index.try_reserve(1)?;
        let at = self.pages.len();
        self.pages.push([0; WORDS as usize / 64]);
        self.index.insert(number, at);
        self.last.set(Some((number, at)));
        Ok(at)
    }

    /// As [`try_insert`](Self::try_insert), where a walk can't do without the answer.
    pub(crate) fn insert(&mut self, oop: Oop) -> bool {
        self.try_insert(oop)
            .expect("there is room for what a walk has seen")
    }

    pub(crate) fn remove(&mut self, oop: Oop) {
        let (number, part, bit) = place(oop);
        if let Some(at) = self.page(number) {
            self.pages[at][part] &= !bit;
        }
    }

    pub(crate) fn clear(&mut self) {
        *self = Addresses::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_has_what_was_put_in_and_nothing_beside_it() {
        // Neighbours in a word of the set, in a page and beyond it, and far away.
        let at = |word: u64| Oop::from_raw((1 << 40) + 8 * word);
        let words = [0, 1, 63, 64, WORDS - 1, WORDS, 3 * WORDS + 5, 1 << 30];
        let mut set = Addresses::default();
        for &word in &words {
            assert!(!set.contains(at(word)), "{word}");
            assert!(set.insert(at(word)), "{word} is new");
            assert!(!set.insert(at(word)), "{word} is there");
        }
        for word in (0..4 * WORDS).chain([(1 << 30) - 1, 1 << 30, (1 << 30) + 1]) {
            assert_eq!(set.contains(at(word)), words.contains(&word), "{word}");
        }
        set.remove(at(64));
        set.remove(at(77));
        assert!(!set.contains(at(64)) && set.contains(at(63)) && !set.contains(at(77)));
        set.clear();
        assert!(words.iter().all(|&word| !set.contains(at(word))));
    }
}
