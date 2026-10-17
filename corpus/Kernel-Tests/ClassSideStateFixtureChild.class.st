"Fixture of ClassSideStateTest (ADR-014): a subclass of ClassSideStateFixture without a class-side
initialize. It shares the class variables Limit and Hits with its superclass and has slots of its
own for the class-side instance variables origin and visits, nil after the boot phase: origin is
sealed with its class side, visits stays a var cell, as the declaring class says."
Class {
	#name : #ClassSideStateFixtureChild,
	#superclass : #ClassSideStateFixture,
	#category : 'Kernel-Tests'
}
