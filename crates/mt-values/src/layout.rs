//! Slot layout of the runtime-protected `ValueDescriptor` object (§1.7.1), shared with the
//! image builder (`mt-boot` mirrors these indices) and the interpreter's reflection primitives
//! (`valueDescriptor`, ADR-004).
//!
//! The descriptor is an instance of the corpus class `ValueDescriptor` (an `IdentityObject`
//! subclass declaring `valueClass fieldNames equalityKey domain constraints`) with one further
//! runtime slot, [`value_descriptor::VERSION`]. It and its three arrays carry the H1 tag
//! [`DESCRIPTOR_TAG`] = `Tag::VALUE`, "immutable contents": every execution may read them through
//! the access barrier and nothing writes them after establishment (§1.10; a reflective write fails
//! with `ImmutableError`). Changing an index is an image-format change: bump
//! [`DESCRIPTOR_LAYOUT_VERSION`].

use mt_core::Tag;

/// Version of the descriptor layout and of the semantic descriptors of the nominal domains,
/// written into every descriptor's [`value_descriptor::VERSION`] slot.
pub const DESCRIPTOR_LAYOUT_VERSION: i64 = 1;

/// The ownership tag of a descriptor object and of its field-name, key and constraint arrays.
pub const DESCRIPTOR_TAG: Tag = Tag::VALUE;

/// Slot indices of a `ValueDescriptor` object (a `Format::Pointers` object of
/// [`value_descriptor::SLOT_COUNT`] slots in the identity branch).
pub mod value_descriptor {
    /// The class object of the described concrete value class (`ClassRecord::class_object`
    /// at declaration time; `nil` when the class object did not exist yet).
    pub const VALUE_CLASS: usize = 0;
    /// `Array` of Symbols: the representation fields in declaration order; its length is the
    /// number of named slots of an instance.
    pub const FIELD_NAMES: usize = 1;
    /// `Array` of SmallIntegers: the 0-based slot indices of the equality-key fields, in key
    /// order (the default key lists every field in declaration order, §1.7.1).
    pub const EQUALITY_KEY: usize = 2;
    /// The equality domain: a SmallInteger holding the nominal [`crate::DomainId`], or the
    /// Symbol naming the privileged domain (`#numeric`, `#text`, `#symbol`, `#bytes`,
    /// `#character`), whose id is fixed ([`crate::PrivilegedDomain::id`]).
    pub const DOMAIN: usize = 3;
    /// `Array` parallel to [`FIELD_NAMES`]: the constraint Symbol of each field
    /// (`#number #integer #text #value #identity`) or `nil`.
    pub const CONSTRAINTS: usize = 4;
    /// SmallInteger: [`super::DESCRIPTOR_LAYOUT_VERSION`] for a nominal domain, the privileged
    /// domain's semantic version otherwise (§1.8.2).
    pub const VERSION: usize = 5;
    /// Number of slots of a descriptor object.
    pub const SLOT_COUNT: usize = 6;
}

#[cfg(test)]
mod tests {
    use super::value_descriptor::*;

    #[test]
    fn descriptor_slots_are_dense_and_distinct() {
        let slots = [
            VALUE_CLASS,
            FIELD_NAMES,
            EQUALITY_KEY,
            DOMAIN,
            CONSTRAINTS,
            VERSION,
        ];
        let mut seen = [false; SLOT_COUNT];
        for s in slots {
            assert!(!seen[s]);
            seen[s] = true;
        }
        assert!(seen.iter().all(|&s| s));
        assert!(super::DESCRIPTOR_TAG.is_value());
    }
}
