"Example 59 of spec §33.6: a class that gains an instance variable while one of its instances is lent
and another is on its way to a new owner (§28.3, 'Layout modification of identity classes').

A crate has a label. Three of them exist when somebody finds that crates need a weight as well:

- one is lent exclusively to a child, which holds it while the class changes;
- one is a member of a unit in escrow: a task has made it, and nobody has claimed it yet;
- one is the program's own.

The change asks none of their owners. The class alone decides, and from one event on every crate has
the variable weight, which holds nil. The loan stays a loan: the child reads and writes the new
variable, and the program gets AccessSuspended until the child has returned the crate. Whoever claims
the other crate finds the variable there.

No method of a crate runs on account of the change, so nobody fills the weight in. Each owner does so
for its own crates, when it has them: nobody else could, for nobody else may write to them.

See docs/understand/programming-model/59-changed-class.md."
Class {
	#name : #Example59ChangedClass,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixtures }
Example59ChangedClass class >> defineCrates [
	"The class of crates, of this example's own making."
	^ Behavior primDefine: {
		#name -> #ExampleCrate.
		#superclass -> #IdentityObject.
		#instVars -> #(#label) }
]

{ #category : #fixtures }
Example59ChangedClass class >> addWeightTo: aClass [
	"The change: the class's own variables after it."
	Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { aClass. #(#label #weight) } } }
]

{ #category : #examples }
Example59ChangedClass >> testEveryCrateHasTheWeight [
	<conforms: 'E-33.6-59'>
	| crates region lent part own receiver claimed seen script |
	crates := Example59ChangedClass defineCrates.
	region := OwnedRegion create.
	lent := region allocateDuring: [ crates new instVarNamed: #label put: 'lent'; yourself ].
	part := region registerSubregionContaining: (Array with: lent).
	own := crates new instVarNamed: #label put: 'own'; yourself.
	receiver := TransferReceiver new.
	(Task
		execute: [ TransferResult build: [ crates new instVarNamed: #label put: 'sent'; yourself ] ]
		transferTo: receiver) observation value.
	self assert: #ready equals: receiver state.
	seen := SharedStorage size: 2 initial: #nothing.
	script := ScheduleScript named: #aClassChangesUnderALoan.
	#(#lent59 #changes59 #changed59 #returns59) do: [ :each | script checkpoint: each ].
	script order: #lent59 before: #changes59.
	script order: #changed59 before: #returns59.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [
					Checkpoint reach: #lent59.
					Checkpoint reach: #returns59.
					seen at: 1 put: (lent instVarNamed: #weight).
					lent instVarNamed: #weight put: 12.
					seen at: 2 put: (lent instVarNamed: #weight) ]
				under: (BorrowRequest exclusive: part).
			Checkpoint reach: #changes59.
			Example59ChangedClass addWeightTo: crates.
			self should: [ lent instVarNamed: #weight ] raise: AccessSuspended.
			Checkpoint reach: #changed59.
			scope join ] ].
	"The child found nil in the new variable and filled it in."
	self assert: nil equals: (seen at: 1).
	self assert: 12 equals: (seen at: 2).
	self assert: 12 equals: (lent instVarNamed: #weight).
	self assert: 'lent' equals: (lent instVarNamed: #label).
	"The claimant does the same with the crate that was in escrow."
	claimed := receiver claim.
	self assert: 'sent' equals: (claimed instVarNamed: #label).
	self assert: nil equals: (claimed instVarNamed: #weight).
	claimed instVarNamed: #weight put: 7.
	self assert: 7 equals: (claimed instVarNamed: #weight).
	"And the program with its own, which was no other before."
	self assert: nil equals: (own instVarNamed: #weight).
	self assert: 'own' equals: (own instVarNamed: #label).
	self assert: crates == own class
]
