//! The class table: `ClassIndex → ClassRecord` (ADR-001: the record holds the optional value
//! descriptor).

use mt_core::{Branch, ClassIndex, Format, Oop};

/// What the heap knows about a class. The Smalltalk-level class object and the value descriptor
/// (built by `mt-values`) are heap objects referenced from here and traced as roots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassRecord {
    /// The class name as a Symbol (a heap object), or [`Oop::NULL`] while booting.
    pub name_symbol: Oop,
    /// The class object itself, or [`Oop::NULL`] while booting.
    pub class_object: Oop,
    /// Format of the instances.
    pub format: Format,
    /// Branch of the instances (§1).
    pub branch: Branch,
    /// Number of named instance variables (fixed slots) of an instance.
    pub instance_size: u32,
    /// The superclass, or `None` for a root class.
    pub superclass: Option<ClassIndex>,
    /// The value descriptor object for a value class (§1.7); `None` for identity classes and
    /// until `mt-values` installs one.
    pub descriptor: Option<Oop>,
}

/// Class indices of the immediate kinds, so that `class_index_of` can answer for any oop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImmediateClasses {
    /// Class of SmallInteger immediates.
    pub small_integer: Option<ClassIndex>,
    /// Class of Character immediates.
    pub character: Option<ClassIndex>,
    /// Class of SmallFloat immediates (reserved).
    pub small_float: Option<ClassIndex>,
}

/// Class table failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassTableError {
    /// All 2²⁴ indices are taken.
    Full,
    /// The index has no record.
    NoSuchClass(ClassIndex),
}

impl std::fmt::Display for ClassTableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClassTableError::Full => f.write_str("the class table is full"),
            ClassTableError::NoSuchClass(i) => write!(f, "class index {} has no record", i.get()),
        }
    }
}

impl std::error::Error for ClassTableError {}

/// The class table. Indices are dense and handed out in definition order.
#[derive(Debug, Default)]
pub struct ClassTable {
    records: Vec<ClassRecord>,
    immediates: ImmediateClasses,
}

impl ClassTable {
    /// Number of defined classes.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// `true` when no class is defined.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The record of `index`, if defined.
    pub fn get(&self, index: ClassIndex) -> Option<&ClassRecord> {
        self.records.get(index.get() as usize)
    }

    /// Appends a class and returns its index.
    pub fn define(&mut self, record: ClassRecord) -> Result<ClassIndex, ClassTableError> {
        let index = ClassIndex::new(
            u32::try_from(self.records.len())
                .ok()
                .filter(|&n| n <= ClassIndex::MAX)
                .ok_or(ClassTableError::Full)?,
        )
        .ok_or(ClassTableError::Full)?;
        self.records.push(record);
        Ok(index)
    }

    /// Replaces the record of an existing class.
    pub fn set(&mut self, index: ClassIndex, record: ClassRecord) -> Result<(), ClassTableError> {
        let slot = self
            .records
            .get_mut(index.get() as usize)
            .ok_or(ClassTableError::NoSuchClass(index))?;
        *slot = record;
        Ok(())
    }

    /// The immediate class indices.
    pub fn immediates(&self) -> ImmediateClasses {
        self.immediates
    }

    /// Sets the immediate class indices.
    pub fn set_immediates(&mut self, immediates: ImmediateClasses) {
        self.immediates = immediates;
    }

    /// Every `(index, record)` pair in index order.
    pub fn iter(&self) -> impl Iterator<Item = (ClassIndex, &ClassRecord)> + '_ {
        self.records
            .iter()
            .enumerate()
            .map(|(i, r)| (ClassIndex::new(i as u32).expect("dense indices"), r))
    }

    /// Visits every oop held by the table (the collector's root enumeration).
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in &mut self.records {
            visitor(&mut r.name_symbol);
            visitor(&mut r.class_object);
            if let Some(d) = &mut r.descriptor {
                visitor(d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(size: u32) -> ClassRecord {
        ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: size,
            superclass: None,
            descriptor: None,
        }
    }

    #[test]
    fn define_get_set_and_iterate() {
        let mut t = ClassTable::default();
        assert!(t.is_empty());
        let a = t.define(record(1)).unwrap();
        let b = t.define(record(2)).unwrap();
        assert_eq!((a.get(), b.get(), t.len()), (0, 1, 2));
        assert_eq!(t.get(b).unwrap().instance_size, 2);
        assert_eq!(t.get(ClassIndex::new(2).unwrap()), None);
        t.set(a, record(7)).unwrap();
        assert_eq!(t.get(a).unwrap().instance_size, 7);
        assert_eq!(
            t.set(ClassIndex::new(9).unwrap(), record(0)),
            Err(ClassTableError::NoSuchClass(ClassIndex::new(9).unwrap()))
        );
        assert_eq!(
            t.iter()
                .map(|(i, r)| (i.get(), r.instance_size))
                .collect::<Vec<_>>(),
            vec![(0, 7), (1, 2)]
        );
        assert_eq!(ClassTableError::Full.to_string(), "the class table is full");
        let mut visited = 0;
        t.trace(&mut |_| visited += 1);
        assert_eq!(
            visited, 4,
            "name and class object of each record; no descriptors"
        );
    }
}
