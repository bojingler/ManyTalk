//! The plan of a changed class layout (§28.3; slice WS-LY0): which slot of an instance goes where
//! when named instance variables are added, removed, moved or renamed. Plain data: no heap, no lock,
//! and no oop but the bindings of [`ClassAfter`]. The heap copies instances by it, the bytecodes' slot numbers are rewritten by it, and
//! the records that hold a slot number beside an object are translated by it, so the three agree.
//!
//! # The correspondence
//!
//! A variable is a declaring class and a name ([`Var`]). [`SlotMap::of`] matches the variables of a
//! class's whole layout before the change with those after it, inherited ones included, in this
//! order:
//!
//! 1. what the change states ([`LayoutChange::renamed`]);
//! 2. the same declaring class and the same name;
//! 3. the same name, where among the variables that 1 and 2 left over exactly one on each side has
//!    it: a variable that moved between a class and its superclass in one change (§28.3: "Fields
//!    correspond by name").
//!
//! What is left over before the change is removed, what is left over after it is added and holds
//! `nil`.
//!
//! # Invariants
//!
//! Checked by [`SlotMap::of`] and [`ReshapePlan::new`], which answer a [`PlanError`]:
//!
//! 1. [`from`](SlotMap::from) and [`named`](SlotMap::named) are inverse: no old slot is named by
//!    two new ones.
//! 2. The first variable of an ephemeron stays the first (its key, which is storage).
//! 3. A layout has at most [`MAX_VARIABLES`] variables and names none twice. Two variables of one
//!    name and different declaring classes may stand in the layout of a class that no name is bound
//!    to, whose superclass got a variable that it had already.
//! 4. A plan holds no class twice and none outside the class table. Where it holds the superclass
//!    of a class too, the superclass's layout is the beginning of the class's, before the change
//!    and after it, and a slot that the superclass keeps, the class keeps at the same number. A
//!    slot that the superclass loses, the class may keep: the variable moved down.
//! 5. A map that changes nothing is left out of its plan.
//!
//! The caller sees to the rest: the plan holds **every** class below a changed one, by the class
//! table and not by the lists of subclasses, which leave out a class that is bound to no name; and
//! between its making and the end of the event nothing has changed that it rests on, which
//! [`ReshapePlan::still_holds`] tells.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::{ClassIndex, Oop};

/// The most named instance variables of a layout: a slot number of the bytecodes has 16 bits.
pub const MAX_VARIABLES: usize = u16::MAX as usize;

/// A named instance variable: the class that declares it, and its name.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Var {
    /// The class that declares it.
    pub declarer: ClassIndex,
    /// Its name.
    pub name: Box<str>,
}

impl Var {
    /// The variable `name` of `declarer`.
    pub fn new(declarer: ClassIndex, name: impl Into<Box<str>>) -> Var {
        Var {
            declarer,
            name: name.into(),
        }
    }
}

impl fmt::Display for Var {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (class {})", self.name, self.declarer.get())
    }
}

/// One affected class as a change describes it: its whole layout before and after, inherited
/// variables first, and what the change states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutChange {
    /// The class.
    pub class: ClassIndex,
    /// Its superclass, which [`ReshapePlan::new`] compares its layout with.
    pub superclass: Option<ClassIndex>,
    /// Whether its instances are ephemerons, whose first variable is the key.
    pub ephemeron: bool,
    /// The variables before the change, in slot order.
    pub old: Vec<Var>,
    /// The variables after it, in slot order.
    pub new: Vec<Var>,
    /// The variables that got another name or another declaring class: what each was and what it
    /// is. Every pair names variables of this class's layouts.
    pub renamed: Vec<(Var, Var)>,
}

/// Where a slot went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum To {
    /// To this named slot, counted from 0.
    At(u32),
    /// Nowhere: its variable is removed.
    Gone,
}

/// Why a change makes no plan. Nothing was changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// A layout has more than [`MAX_VARIABLES`] variables.
    TooMany {
        /// The class.
        class: ClassIndex,
        /// How many its layout has.
        variables: usize,
    },
    /// A layout names a variable twice.
    Twice {
        /// The class.
        class: ClassIndex,
        /// The variable.
        variable: Var,
    },
    /// The change states a correspondence of a variable that the layout of that side has not.
    Unknown {
        /// The class.
        class: ClassIndex,
        /// The variable.
        variable: Var,
    },
    /// The change states two correspondences of one variable.
    StatedTwice {
        /// The class.
        class: ClassIndex,
        /// The variable.
        variable: Var,
    },
    /// The first variable of an ephemeron is another one after the change.
    KeyMoved {
        /// The class.
        class: ClassIndex,
    },
    /// Two maps of one class.
    ClassTwice {
        /// The class.
        class: ClassIndex,
    },
    /// A class beyond the class table.
    NoSuchClass {
        /// The class.
        class: ClassIndex,
    },
    /// The layout of a class doesn't begin with its superclass's.
    NotBelow {
        /// The class.
        class: ClassIndex,
        /// Its superclass.
        superclass: ClassIndex,
    },
    /// A class and its superclass send a slot that both have to different places.
    Apart {
        /// The class.
        class: ClassIndex,
        /// Its superclass.
        superclass: ClassIndex,
        /// The slot, before the change.
        slot: u32,
    },
}

impl PlanError {
    /// The refusal as a sentence, with the classes called what `name` calls them: a reader of the image
    /// knows their names and no numbers.
    pub fn sentence(&self, name: impl Fn(ClassIndex) -> String) -> String {
        // A variable of the class that the sentence is about needs no more than its name.
        let of = |class: &ClassIndex, variable: &Var| {
            if variable.declarer == *class {
                variable.name.to_string()
            } else {
                format!("{} of {}", variable.name, name(variable.declarer))
            }
        };
        match self {
            PlanError::TooMany { class, variables } => format!(
                "{} would have {variables} instance variables, more than {MAX_VARIABLES}",
                name(*class)
            ),
            PlanError::Twice { class, variable } => {
                format!("{} names {} twice", name(*class), of(class, variable))
            }
            PlanError::Unknown { class, variable } => format!(
                "{} has no variable {} that the change could state",
                name(*class),
                of(class, variable)
            ),
            PlanError::StatedTwice { class, variable } => format!(
                "the change of {} states {} twice: a variable gets one other name, and no two get the same",
                name(*class),
                of(class, variable)
            ),
            PlanError::KeyMoved { class } => format!(
                "the first variable of {}, an ephemeron's key, would be another one",
                name(*class)
            ),
            PlanError::ClassTwice { class } => {
                format!("{} stands in the plan twice", name(*class))
            }
            PlanError::NoSuchClass { class } => {
                format!("{} is not in the class table", name(*class))
            }
            PlanError::NotBelow { class, superclass } => format!(
                "the layout of {} does not begin with that of its superclass {}",
                name(*class),
                name(*superclass)
            ),
            PlanError::Apart {
                class,
                superclass,
                slot,
            } => format!(
                "{} and its superclass {} send slot {slot} to different places",
                name(*class),
                name(*superclass)
            ),
        }
    }
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.sentence(|class| format!("class {}", class.get())))
    }
}

impl std::error::Error for PlanError {}

/// What a change does to the slots of one class's instances and to the slot numbers in the code
/// compiled for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotMap {
    class: ClassIndex,
    superclass: Option<ClassIndex>,
    from: Box<[Option<u32>]>,
    to: Box<[To]>,
    old: Box<[Var]>,
    new: Box<[Var]>,
    moves_numbers: bool,
}

impl SlotMap {
    /// The map of `change`, by the module's correspondence. Refuses what would break its invariants
    /// 1 to 3.
    pub fn of(change: LayoutChange) -> Result<SlotMap, PlanError> {
        let LayoutChange {
            class,
            superclass,
            ephemeron,
            old,
            new,
            renamed,
        } = change;
        let old_at = positions(class, &old)?;
        let new_at = positions(class, &new)?;
        let mut to = vec![To::Gone; old.len()];
        let mut from = vec![None; new.len()];
        let mut join = |o: usize, n: usize| {
            to[o] = To::At(n as u32);
            from[n] = Some(o as u32);
        };
        // 1. What the change states.
        let mut stated_old = vec![false; old.len()];
        let mut stated_new = vec![false; new.len()];
        for (was, is) in &renamed {
            let find = |at: &HashMap<&Var, usize>, variable: &Var| {
                at.get(variable).copied().ok_or_else(|| PlanError::Unknown {
                    class,
                    variable: variable.clone(),
                })
            };
            let (o, n) = (find(&old_at, was)?, find(&new_at, is)?);
            for (stated, at, variable) in [(&mut stated_old, o, was), (&mut stated_new, n, is)] {
                if std::mem::replace(&mut stated[at], true) {
                    return Err(PlanError::StatedTwice {
                        class,
                        variable: variable.clone(),
                    });
                }
            }
            join(o, n);
        }
        // 2. The same declaring class and name.
        for (o, variable) in old.iter().enumerate() {
            if let Some(&n) = new_at.get(variable)
                && !stated_old[o]
                && !stated_new[n]
            {
                join(o, n);
            }
        }
        // 3. The same name, once on each side among what is left over.
        let old_left = left_over(&old, |o| to[o] == To::Gone);
        let new_left = left_over(&new, |n| from[n].is_none());
        for (name, o) in old_left {
            if let (Some(o), Some(&Some(n))) = (o, new_left.get(name)) {
                to[o] = To::At(n as u32);
                from[n] = Some(o as u32);
            }
        }
        if ephemeron && from.first().copied().flatten() != Some(0) {
            return Err(PlanError::KeyMoved { class });
        }
        let moves_numbers = to.iter().enumerate().any(|(o, t)| *t != To::At(o as u32));
        Ok(SlotMap {
            class,
            superclass,
            from: from.into(),
            to: to.into(),
            old: old.into(),
            new: new.into(),
            moves_numbers,
        })
    }

    /// The class.
    pub fn class(&self) -> ClassIndex {
        self.class
    }

    /// The superclass that the change named.
    pub fn superclass(&self) -> Option<ClassIndex> {
        self.superclass
    }

    /// How many named slots an instance had.
    #[inline]
    pub fn old_named(&self) -> u32 {
        self.to.len() as u32
    }

    /// How many it has after the change.
    #[inline]
    pub fn new_named(&self) -> u32 {
        self.from.len() as u32
    }

    /// For each new named slot the old one that it takes its contents from; `None` where the
    /// variable is added and holds `nil`.
    #[inline]
    pub fn from(&self) -> &[Option<u32>] {
        &self.from
    }

    /// Where the named slot `old` went.
    ///
    /// # Panics
    ///
    /// When `old` is no named slot of the old layout.
    #[inline]
    pub fn named(&self, old: u32) -> To {
        self.to[old as usize]
    }

    /// Where the slot `old` of an instance went, counted from 0 over its named slots and on over
    /// its indexed ones: a named slot by the map, an indexed one by the difference of the named
    /// parts.
    /// `None` where its variable is removed.
    #[inline]
    pub fn physical(&self, old: usize) -> Option<usize> {
        match self.to.get(old) {
            Some(To::At(new)) => Some(*new as usize),
            Some(To::Gone) => None,
            None => Some(old - self.to.len() + self.from.len()),
        }
    }

    /// The length after the change of an instance that had `old` slots, its named ones included; a
    /// resized instance's logical length as well.
    ///
    /// # Panics
    ///
    /// When `old` is less than the named slots of the old layout: no instance is shorter.
    #[inline]
    pub fn len(&self, old: usize) -> usize {
        let indexed = old
            .checked_sub(self.to.len())
            .expect("an instance has at least its class's named slots");
        indexed + self.from.len()
    }

    /// Whether a number in the code compiled for the class changes: an old slot is gone or has
    /// another number. Variables added at the end move none.
    #[inline]
    pub fn moves_numbers(&self) -> bool {
        self.moves_numbers
    }

    /// Whether the instances get another shape: a number moves or the named part has another
    /// length. Not where variables are renamed in their places alone.
    #[inline]
    pub fn reshapes(&self) -> bool {
        self.moves_numbers || self.to.len() != self.from.len()
    }

    /// The variables before the change, in slot order.
    pub fn old_vars(&self) -> &[Var] {
        &self.old
    }

    /// The variables after it, in slot order.
    pub fn new_vars(&self) -> &[Var] {
        &self.new
    }

    /// Whether the map changes nothing, not even a name.
    fn is_same(&self) -> bool {
        !self.reshapes() && self.old == self.new
    }
}

/// The place of each variable of a layout of `class`, which names none twice.
fn positions(class: ClassIndex, layout: &[Var]) -> Result<HashMap<&Var, usize>, PlanError> {
    if layout.len() > MAX_VARIABLES {
        return Err(PlanError::TooMany {
            class,
            variables: layout.len(),
        });
    }
    let mut at = HashMap::with_capacity(layout.len());
    for (k, variable) in layout.iter().enumerate() {
        if at.insert(variable, k).is_some() {
            return Err(PlanError::Twice {
                class,
                variable: variable.clone(),
            });
        }
    }
    Ok(at)
}

/// By name, the place of the one variable of `layout` that is `left` over, or `None` where several
/// of the name are.
fn left_over(layout: &[Var], left: impl Fn(usize) -> bool) -> HashMap<&str, Option<usize>> {
    let mut by_name = HashMap::new();
    for (k, variable) in layout.iter().enumerate().filter(|(k, _)| left(*k)) {
        by_name
            .entry(&*variable.name)
            .and_modify(|one| *one = None)
            .or_insert(Some(k));
    }
    by_name
}

/// What one change does to every class that it affects, and what it rests on: the code epoch and
/// the length of the class table when it was made. A clone shares the maps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReshapePlan {
    /// By class.
    maps: Arc<[SlotMap]>,
    /// A bit a class of the table: whether the plan has a map of it.
    bits: Arc<[u64]>,
    /// For each word of `bits`, how many maps the words before it stand for.
    ranks: Arc<[u32]>,
    classes: usize,
    code_epoch: u64,
}

impl ReshapePlan {
    /// The plan of `maps` over a class table of `classes` records, made at the code epoch
    /// `code_epoch`. A map that changes nothing is left out; what would break the module's
    /// invariant 4 is refused.
    pub fn new(
        maps: Vec<SlotMap>,
        classes: usize,
        code_epoch: u64,
    ) -> Result<ReshapePlan, PlanError> {
        let mut maps = maps;
        maps.sort_by_key(SlotMap::class);
        for pair in maps.windows(2) {
            if pair[0].class == pair[1].class {
                return Err(PlanError::ClassTwice {
                    class: pair[0].class,
                });
            }
        }
        // Before the maps that change nothing go: a superclass whose layout stays says as much
        // about the class below it as one whose layout changes.
        for map in &maps {
            if map.class.get() as usize >= classes {
                return Err(PlanError::NoSuchClass { class: map.class });
            }
            if let Some(superclass) = map.superclass
                && let Ok(at) = maps.binary_search_by_key(&superclass, SlotMap::class)
            {
                is_below(map, &maps[at])?;
            }
        }
        maps.retain(|map| !map.is_same());
        let mut bits = vec![0u64; classes.div_ceil(64)];
        for map in &maps {
            let class = map.class.get();
            bits[(class / 64) as usize] |= 1 << (class % 64);
        }
        let ranks = bits
            .iter()
            .scan(0, |before, word| {
                let rank = *before;
                *before += word.count_ones();
                Some(rank)
            })
            .collect();
        Ok(ReshapePlan {
            maps: maps.into(),
            bits: bits.into(),
            ranks,
            classes,
            code_epoch,
        })
    }

    /// The map of `class`, `None` where the change leaves it as it is.
    #[inline]
    pub fn map(&self, class: ClassIndex) -> Option<&SlotMap> {
        self.maps.get(self.position(class)?)
    }

    /// The place of the map of `class` in [`maps`](Self::maps).
    #[inline]
    pub fn position(&self, class: ClassIndex) -> Option<usize> {
        let (word, bit) = ((class.get() / 64) as usize, class.get() % 64);
        let bits = *self.bits.get(word)?;
        if bits >> bit & 1 == 0 {
            return None;
        }
        let before = (bits & ((1 << bit) - 1)).count_ones();
        Some((self.ranks[word] + before) as usize)
    }

    /// The maps, by class.
    pub fn maps(&self) -> &[SlotMap] {
        &self.maps
    }

    /// Whether a number in some code changes ([`SlotMap::moves_numbers`]).
    pub fn moves_numbers(&self) -> bool {
        self.maps.iter().any(SlotMap::moves_numbers)
    }

    /// Whether the instances of some class get another shape ([`SlotMap::reshapes`]).
    pub fn reshapes(&self) -> bool {
        self.maps.iter().any(SlotMap::reshapes)
    }

    /// Whether what the plan rests on is as it was: a class table of `classes` records and the code
    /// epoch `code_epoch`. Else another plan has to be made.
    pub fn still_holds(&self, classes: usize, code_epoch: u64) -> bool {
        self.classes == classes && self.code_epoch == code_epoch
    }
}

/// Invariant 4 for `map` and the map of its superclass.
fn is_below(map: &SlotMap, above: &SlotMap) -> Result<(), PlanError> {
    let (class, superclass) = (map.class, above.class);
    if !map.old.starts_with(&above.old) || !map.new.starts_with(&above.new) {
        return Err(PlanError::NotBelow { class, superclass });
    }
    for (slot, (mine, its)) in map.to.iter().zip(&above.to).enumerate() {
        if matches!(its, To::At(_)) && mine != its {
            return Err(PlanError::Apart {
                class,
                superclass,
                slot: slot as u32,
            });
        }
    }
    Ok(())
}

#[cfg(any(test, feature = "testing"))]
pub mod testing;
/// What a method that comes with a change of classes finds of its own class once the change is there,
/// and the class objects don't show yet (§28.3): for who assembles the method before the change. The
/// default is the class as it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassAfter<'a> {
    /// How many named instance variables an instance has.
    pub variables: Option<u32>,
    /// The class variables that the change adds to the class or to one above it: the name of the
    /// class that gets it, its own name and its binding.
    pub class_variables: &'a [(String, String, Oop)],
}

#[cfg(test)]
mod tests;
