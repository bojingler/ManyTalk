//! Slot indices the interpreter reads or writes, aliased from `mt_core::layout` (the single
//! source of truth shared with the image builder) under the names this crate was written
//! against, plus the global names it resolves at start-up.

use mt_core::layout;

/// `Exception` instances (`corpus/Kernel-Exceptions/Exception.class.st`).
pub mod exception_object {
    /// `messageText`: a String or `nil`.
    pub const PLACEHOLDER_MESSAGE_TEXT: usize = super::layout::exception_object::MESSAGE_TEXT;
    /// `signalContext`: the `Context` of the activation that sent `signal`.
    pub const PLACEHOLDER_SIGNAL_CONTEXT: usize = super::layout::exception_object::SIGNAL_CONTEXT;
}

/// `Message` instances (`corpus/Kernel-Objects/Message.class.st`).
pub mod message_object {
    /// The selector Symbol.
    pub const PLACEHOLDER_SELECTOR: usize = super::layout::message_object::SELECTOR;
    /// The Array of arguments.
    pub const PLACEHOLDER_ARGUMENTS: usize = super::layout::message_object::ARGUMENTS;
    /// Number of named slots.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::message_object::SLOT_COUNT;
}

/// The primitive declaration in `mt_bytecode::layout::method::PRIMITIVE`.
pub mod primitive_declaration {
    /// The primitive name Symbol.
    pub const PLACEHOLDER_NAME: usize = super::layout::primitive_declaration::NAME;
    /// The module Symbol or `nil`.
    pub const PLACEHOLDER_MODULE: usize = super::layout::primitive_declaration::MODULE;
    /// The effect-category Symbol.
    pub const PLACEHOLDER_EFFECT: usize = super::layout::primitive_declaration::EFFECT;
    /// SmallInteger slot index of the `error:` temporary, or `nil`.
    pub const PLACEHOLDER_ERROR_VARIABLE: usize =
        super::layout::primitive_declaration::ERROR_VARIABLE;
}

/// A pragma entry in `mt_bytecode::layout::method::PRAGMAS`.
pub mod pragma_object {
    /// The pragma selector Symbol.
    pub const PLACEHOLDER_SELECTOR: usize = super::layout::pragma_object::SELECTOR;
    /// The Array of literal arguments.
    pub const PLACEHOLDER_ARGUMENTS: usize = super::layout::pragma_object::ARGUMENTS;
}

/// `OwnedRegion` instances (`corpus/Kernel-Ownership/OwnedRegion.class.st`).
pub mod owned_region_object {
    /// The `RegionDescriptor`.
    pub const PLACEHOLDER_DESCRIPTOR: usize = super::layout::owned_region_object::DESCRIPTOR;
    /// The `RegionControl`.
    pub const PLACEHOLDER_CONTROL: usize = super::layout::owned_region_object::CONTROL;
}

/// `RegionDescriptor` instances.
pub mod region_descriptor_object {
    /// SmallInteger: the region id.
    pub const PLACEHOLDER_REGION_ID: usize = super::layout::region_descriptor_object::REGION_ID;
}

/// `RegionControl` instances: two runtime-protected indexed slots.
pub mod region_control_object {
    /// SmallInteger: the region id.
    pub const PLACEHOLDER_REGION_ID: usize = super::layout::region_control_object::REGION_ID;
    /// The `RegionDescriptor` of the region (for `regionControlDescriptor`).
    pub const PLACEHOLDER_DESCRIPTOR: usize = super::layout::region_control_object::DESCRIPTOR;
    /// Number of indexed slots.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::region_control_object::SLOT_COUNT;
}

/// `Association` values.
pub mod association_object {
    /// The key.
    pub const PLACEHOLDER_KEY: usize = super::layout::association_object::KEY;
    /// The value.
    pub const PLACEHOLDER_VALUE: usize = super::layout::association_object::VALUE;
    /// Number of fields.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::association_object::SLOT_COUNT;
}

/// The capture template of a `SafeCallable` (`mt_core::layout::safe_callable_template`).
pub mod safe_callable_template {
    /// Entries per captured binding.
    pub const PLACEHOLDER_STRIDE: usize = super::layout::safe_callable_template::STRIDE;
}

/// Globals the interpreter resolves by name because they are not well-known classes.
pub mod global_names {
    /// Class of `OwnedRegion control`.
    pub const REGION_CONTROL: &str = "RegionControl";
    /// Class of `OwnedRegion descriptor`.
    pub const REGION_DESCRIPTOR: &str = "RegionDescriptor";
    /// Value class used by `methodPragmas`.
    pub const ASSOCIATION: &str = "Association";
    /// Class used by `behaviorMethodDictionary`.
    pub const IDENTITY_DICTIONARY: &str = "IdentityDictionary";
    /// Signalled by `behaviorInstallMethod` for protected selectors of value classes.
    pub const PROTECTED_SEMANTICS_ERROR: &str = "ProtectedSemanticsError";
    /// Signalled before effect by primitives forbidden in a transaction (ADR-006 hook 9).
    pub const TRANSACTION_EFFECT_ERROR: &str = "TransactionEffectError";
}
