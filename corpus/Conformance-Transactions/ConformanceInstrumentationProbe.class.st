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
three shared writes only. Shared's only writer is bumpShared (ADR-014). The whole scenario runs
since WS-A9.4, the last slice the harness named (ADR-019 R); runCellScenario, the same without the
shared region and the var class variable, runs C.10's cell legs since WS-T1.2
(mt-conformance::tx_rows::cell_legs_record_rollback_state_only), and runBindingScenario, the
same without the shared region, adds the var class variable since WS-T2.2, under its binding's
own orec (mt-conformance::tx_rows::binding_legs_record_rollback_state_only; both companions of
the row)."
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
ConformanceInstrumentationProbe class >> holdingScript [
	"The script that holds the instrumented child at #atomicBeforeCommit, #atomicCommitted and
	#outsideAttempt341 until the harness arrives at #release341a, #release341b and #release341c."
	| script |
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
	^ script
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> runScenario [
	"Install the holding script and run the instrumented child under an exclusive borrow of a
	managed storage; uninstall the script on every exit and answer the child's value."
	| script granted reference other region object |
	script := self holdingScript.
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
ConformanceInstrumentationProbe class >> runCellScenario [
	"C.10's cell legs (WS-T1.2): runScenario without the shared region and the var class
	variable, which waited for WS-A9.4 and WS-T2.2 — the same holds over the same child, whose
	attempt writes the owned Array, its own object, the Granted cell and the other storage's
	cell."
	| script granted reference other |
	script := self holdingScript.
	granted := SharedStorage managedSize: 1 initial: 0.
	reference := granted readWrite.
	other := SharedStorage size: 1 initial: 0.
	script install.
	^ [ TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ ConformanceInstrumentationProbe accessCells: reference other: other ]
				under: (BorrowRequest exclusive: granted footprint).
			scope join.
			child value ] ]
		ensure: [ script uninstall ]
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> runBindingScenario [
	"C.10's legs without the shared region (WS-T2.2): runCellScenario's child, whose attempt also
	reads and writes the var class variable Shared — a region-0 location under its binding's own
	orec (ADR-019 D.1, D.7); the shared region's leg is runScenario's (WS-A9.4)."
	| script granted reference other |
	script := self holdingScript.
	granted := SharedStorage managedSize: 1 initial: 0.
	reference := granted readWrite.
	other := SharedStorage size: 1 initial: 0.
	script install.
	^ [ TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ ConformanceInstrumentationProbe accessBindings: reference other: other ]
				under: (BorrowRequest exclusive: granted footprint).
			scope join.
			child value ] ]
		ensure: [ script uninstall ]
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> accessBindings: aGrantedReference other: aCell [
	"The instrumented child of runBindingScenario: the cell legs and the var class variable inside
	Transaction atomic:, then the same accesses outside it, held at #outsideAttempt341."
	| owned |
	Processor activeProcess name: 'instrumented341'.
	owned := Array with: 0 with: 0.
	Transaction atomic: [
		ConformanceInstrumentationProbe accessOwned: owned granted: aGrantedReference other: aCell.
		ConformanceInstrumentationProbe bumpShared ].
	ConformanceInstrumentationProbe accessOwned: owned granted: aGrantedReference other: aCell.
	ConformanceInstrumentationProbe bumpShared.
	Checkpoint reach: #outsideAttempt341.
	^ #done
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> accessCells: aGrantedReference other: aCell [
	"The instrumented child of runCellScenario: C.10's cell legs inside Transaction atomic:, then
	the same accesses outside it, held at #outsideAttempt341."
	| owned |
	Processor activeProcess name: 'instrumented341'.
	owned := Array with: 0 with: 0.
	Transaction atomic: [
		ConformanceInstrumentationProbe accessOwned: owned granted: aGrantedReference other: aCell ].
	ConformanceInstrumentationProbe accessOwned: owned granted: aGrantedReference other: aCell.
	Checkpoint reach: #outsideAttempt341.
	^ #done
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
	self accessOwned: anOwnedArray granted: aGrantedReference other: aCell.
	anObject at: 1 put: (anObject at: 1) + 1.
	self bumpShared
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> bumpShared [
	"The var class variable's writer (ADR-014): one read and one write of a region-0 location under
	its binding's own orec (ADR-019 D.1, D.7)."
	Shared := Shared + 1
]

{ #category : #scenario }
ConformanceInstrumentationProbe class >> accessOwned: anOwnedArray granted: aGrantedReference other: aCell [
	"C.10's cell legs, by storage class: an owner-only slot written twice and read, an object
	allocated here written, a Granted cell written, and a shared cell read and written."
	| own |
	anOwnedArray at: 1 put: 1.
	anOwnedArray at: 1 put: 2.
	anOwnedArray at: 1.
	own := Array new: 1.
	own at: 1 put: #mine.
	aGrantedReference at: 1 put: 1.
	aCell at: 1 put: (aCell at: 1) + 1
]
