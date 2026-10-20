"Fixture of R-3.4.1-01's Rust harness, mt-conformance::tx_rows::owner_only_access_records_rollback_state_only
(spec §3.4.1 'Instrumentation follows authority'; ADR-019 C.10): the Smalltalk half of the
scenario, which the harness runs and holds while it reads the attempt's census
(mt_process::attempt::Census) from the held process. runScenario installs a script that holds
the instrumented process — a structured child named instrumented341, holding an ordinary
exclusive borrow of a SharedStorage — at #atomicBeforeCommit (its attempt's logs complete), at
#atomicCommitted (the commit done) and at #outsideAttempt341 (the same accesses made outside a
transaction), each until the harness arrives at #release341a, #release341b or #release341c,
and answers #done once the child has settled. Inside the attempt the child writes an owned
Array's slot twice and reads it, writes an object it allocated itself, writes the Granted cell of
the borrowed storage, and reads and writes another storage's cell, a shared region's object and
the var class variable Shared; C.10 expects undo entries for the owned slot (once) and the
Granted cell only, read-set entries for the three shared reads only and redo entries for the
three shared writes only. Shared's only writer is accessOwned:granted:other:regionObject:
(ADR-014). Nothing runs before the slices the harness names have merged (ADR-019 R)."
Class {
	#name : #ConformanceInstrumentationProbe,
	#superclass : #IdentityObject,
	#classVars : [ 'var Shared' ],
	#category : 'Conformance-Transactions'
}

{ #category : #'class initialization' }
ConformanceInstrumentationProbe class >> initialize [
	"Boot phase: the shared binding starts at 0."
	Shared := 0
]

{ #category : #'instance creation' }
ConformanceInstrumentationProbe class >> new [
	^ self shouldNotImplement
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> runScenario [
	"Install the holding script and run the instrumented child under an exclusive borrow of a
	managed storage; uninstall the script on every exit and answer the child's value."
	| script granted reference other region object |
	script := ScheduleScript named: #ownerOnlyAccessRecordsRollbackStateOnly.
	script checkpoint: #atomicBeforeCommit for: 'instrumented341' occurrence: 1.
	script checkpoint: #atomicCommitted for: 'instrumented341' occurrence: 1.
	script checkpoint: #outsideAttempt341 for: 'instrumented341'.
	script checkpoint: #release341a.
	script checkpoint: #release341b.
	script checkpoint: #release341c.
	script order: #release341a before: #atomicBeforeCommit.
	script order: #release341b before: #atomicCommitted.
	script order: #release341c before: #outsideAttempt341.
	granted := SharedStorage managedSize: 1 initial: 0.
	reference := granted readWrite.
	other := SharedStorage size: 1 initial: 0.
	region := SharedRegion create.
	object := region allocateDuring: [ Array with: 0 ].
	script install.
	^ [ TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ ConformanceInstrumentationProbe accessAll: reference other: other regionObject: object ]
				under: (BorrowRequest exclusive: granted footprint).
			scope join.
			child value ] ]
		ensure: [ script uninstall ]
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> accessAll: aGrantedReference other: aCell regionObject: anObject [
	"The instrumented child: the accesses of C.10 inside Transaction atomic:, then the same
	accesses outside it, held at #outsideAttempt341."
	| owned |
	Processor activeProcess name: 'instrumented341'.
	owned := Array with: 0 with: 0.
	Transaction atomic: [
		ConformanceInstrumentationProbe accessOwned: owned granted: aGrantedReference other: aCell regionObject: anObject ].
	ConformanceInstrumentationProbe accessOwned: owned granted: aGrantedReference other: aCell regionObject: anObject.
	Checkpoint reach: #outsideAttempt341.
	^ #done
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> accessOwned: anOwnedArray granted: aGrantedReference other: aCell regionObject: anObject [
	"C.10's accesses, by storage class: an owner-only slot written twice and read, an object
	allocated here written, a Granted cell written, and a shared cell, a shared region's slot and
	a var class variable each read and written."
	| own |
	anOwnedArray at: 1 put: 1.
	anOwnedArray at: 1 put: 2.
	anOwnedArray at: 1.
	own := Array new: 1.
	own at: 1 put: #mine.
	aGrantedReference at: 1 put: 1.
	aCell at: 1 put: (aCell at: 1) + 1.
	anObject at: 1 put: (anObject at: 1) + 1.
	Shared := Shared + 1
]
