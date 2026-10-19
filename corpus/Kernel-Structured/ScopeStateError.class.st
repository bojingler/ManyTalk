"I am signalled by a control operation on a TaskScope in the wrong state (spec §10.9; ADR-018
E.3, E.6): fork: on a scope that a join or its exit has closed, and any control operation after
the scope exited. Signalled before any effect. A ScopedResult asked for its value or outcome
before its fork has settled waits for the fork instead (§10.3 as revised on 2026-10-19)."
Class {
	#name : #ScopeStateError,
	#superclass : #Error,
	#category : 'Kernel-Structured'
}
