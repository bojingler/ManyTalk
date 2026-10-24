"Fixture of ClassSideStateTest's forms legs (ADR-021 F.1): a subclass of ClassSideFormsFixture
without declarations of its own. It shares the class variables Cache, Count and Current — one
facility each, the superclass's — and has a slot of its own for the local class-side instance
variable tally, bound to a ProcessLocal of its own by its generated initializeDeclaredBindings
(the one method the boot generates for a class that declares nothing itself)."
Class {
	#name : #ClassSideFormsFixtureChild,
	#superclass : #ClassSideFormsFixture,
	#category : 'Kernel-Tests'
}
