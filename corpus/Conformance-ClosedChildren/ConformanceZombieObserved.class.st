"Fixture (F-34.3-059; spec §16.3, §16.7.2): what a member signals when it observes two locations
that no single committed state explains together — the old value of one beside the new value of
the other, a 'zombie' view. Signalled inside a member it would cross as the member's failure and
reach the parent in the operation's CollectionFailure; it is never signalled, because a read
whose version exceeds the member's read version extends the member's view, and the extension
revalidates every read the view depends on (ADR-020 C.4, C.5)."
Class {
	#name : #ConformanceZombieObserved,
	#superclass : #Error,
	#escapeSchema : { #tag : #ConformanceZombieObserved, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-ClosedChildren'
}
