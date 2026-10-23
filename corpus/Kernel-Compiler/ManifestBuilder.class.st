"I will build the capture manifests of a method's blocks (spec §6.8.3, §6.8.8; ADR-021 B.1), the
mirror of the manifests mt_compiler::codegen records while it compiles: for every real block the
outer slots it or a nested block uses, each classified by its slot kind — an immutable binding
imported by copy (arguments, assign-once and initialised temporaries, inlined parameters), a mutable
cell (a var temporary, or every plain temporary under #classic) —, self when the receiver, an
instance variable or super is used, the home descriptor (class, selector, depth) and whether a
non-local return occurs lexically, answered as ManifestModels for the BlockModels. A skeleton in
slice WS-B6.1, which fixed ManifestModel's shape; slice WS-B6.2 builds me, with
ManifestBuilderTest (ADR-021 J.3)."
Class {
	#name : #ManifestBuilder,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}
