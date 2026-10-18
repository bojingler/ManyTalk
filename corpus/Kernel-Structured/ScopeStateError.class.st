"I am signalled by a control operation on a TaskScope in the wrong state (spec §10.9; ADR-018
E.3, E.6–E.7): fork: on a scope that a join or its exit has closed, any control operation after
the scope exited, and ScopedResult >> value or outcome before the scope has settled. Signalled
before any effect."
Class {
	#name : #ScopeStateError,
	#superclass : #Error,
	#category : 'Kernel-Structured'
}
