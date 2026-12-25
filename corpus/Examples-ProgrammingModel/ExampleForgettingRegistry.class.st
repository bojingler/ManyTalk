"A corpus idiom beside the numbered examples (ADR-023 E.1, E.2; spec §28.4; slice WS-W2.1): a
registry of identity objects that forgets them. ExampleOpenDocuments lists the documents a process
has open in a WeakIdentitySet, so that a program can ask what is open without the registry
keeping any document alive:

	| registry report draft |
	registry := ExampleOpenDocuments new.
	report := registry open: 'report'.
	draft := registry open: 'draft'.
	registry open: 'scratch'.
	registry titles. ""#('draft' 'report' 'scratch') until a collection forgets 'scratch'""

Nothing holds the scratch document but the registry, so a collection may forget it at any moment,
and after one it is gone; the report and the draft, which the program's variables hold, stay
until the program lets go of them. The registry gets no message when a document goes — nothing is
finalized; a document owning an external resource closes it through its own protocol
(Companion §1.4) —, and its count is the documents open at the moment it is asked. The standard
Smalltalk form, a weak collection and ordinary messages, is the whole idiom (D6): no syntax, no
pragma, no notification.

Where weakness works (E.2): the registry is the process's own, allocated in its region; one bound
in class-side state, a global or a shared region holds strongly in M8, as one inside a transaction
or in lent storage does for the time being (ADR-023 B.2). The test forces the collection with
RuntimeDiagnostics collectGarbage and asserts only what the contract promises (A.4): a document
the program holds is never forgotten, and one nothing holds is gone after the collection — which
under manytalk --level0 holds once no speculative attempt holds it either: a resolved attempt keeps
its result and the temporaries of the frame that issued it until its process's next candidate
send after that frame has returned (ADR-022 D.5), so the test runs the example with candidacy off
(RuntimeDiagnostics withoutLevelZeroDo:)."
Class {
	#name : #ExampleForgettingRegistry,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #support }
ExampleForgettingRegistry >> openScratchIn: aRegistry [
	"Opens a document and lets go of it as this frame returns: only aRegistry reaches it then."
	aRegistry open: 'scratch'
]

{ #category : #support }
ExampleForgettingRegistry >> forgetTheDocumentsNothingHolds [
	"The example: three documents opened, two of them held — after a collection the registry
	lists the held ones alone —; once the program lets go of the draft too, the next collection
	forgets it."
	| registry report var draft |
	registry := ExampleOpenDocuments new.
	report := registry open: 'report'.
	draft := registry open: 'draft'.
	self openScratchIn: registry.
	RuntimeDiagnostics collectGarbage.
	self assert: registry titles equals: #('draft' 'report') asArray.
	self assert: registry size equals: 2.
	draft := nil.
	RuntimeDiagnostics collectGarbage.
	self assert: registry titles equals: #('report') asArray.
	self assert: registry size equals: 1.
	self assert: report title equals: 'report'
]

{ #category : #tests }
ExampleForgettingRegistry >> testARegistryForgetsTheDocumentsNothingHolds [
	"The example (forgetTheDocumentsNothingHolds), with restricted Level 0's candidacy off for its
	extent, so that under manytalk --level0 no speculative attempt holds the draft past the
	collection after the program let go of it (the class comment)."
	RuntimeDiagnostics withoutLevelZeroDo: [ self forgetTheDocumentsNothingHolds ]
]
