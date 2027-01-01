"The name of a process (Process >> name and name:). Any process can read it at any time (spec §8.11.7), also while
the process that gave it runs a transaction, so the process keeps a completed copy of the String, made outside every
transaction. The name is a label: a transaction gives it at once, and an abort leaves it (§4.9; F-34.3-906, whose
test is in ConformanceRollbackTest). Only a completed String is a name, and a completed String holds UTF-8 (§1.8)."
Class {
	#name : #ProcessNameTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixtures }
ProcessNameTest class >> string: bytes [
	"A String of bytes, under construction."
	| string |
	string := String basicNew: bytes size.
	1 to: bytes size do: [ :index | string basicAt: index put: (bytes at: index) ].
	^ string
]

{ #category : #fixtures }
ProcessNameTest class >> errorOfNaming: anObject [
	"The class of the error with which the active process refuses anObject as its name, or nil."
	^ [ Processor activeProcess name: anObject. nil ] on: Error do: [ :e | e return: e class ]
]

{ #category : #fixtures }
ProcessNameTest class >> script: aSymbol [
	"The reader takes the name after #named and lets the transaction go on with #read."
	| script |
	script := ScheduleScript named: aSymbol.
	script checkpoint: #named.
	script checkpoint: #read.
	script order: #read before: #named.
	^ script
]

{ #category : #'tests - transactions' }
ProcessNameTest >> testANameGivenInANestedTransactionThatAbortsStays [
	"The outer transaction commits, and the process has the name that the inner one gave last (§4.9)."
	| cells var read |
	cells := SharedStorage size: 1 initial: nil.
	self runSchedule: (ProcessNameTest script: #nameReadFromANestedAbort) during: [ | process |
		process := [
			cells at: 1 put: Processor activeProcess.
			Transaction atomic: [
				Processor activeProcess name: 'outer' , 1 printString.
				[ Transaction atomicNested: [
					Processor activeProcess name: 'inner' , 2 printString.
					Checkpoint reach: #named.
					Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ] ] ] future.
		Checkpoint await: #named.
		read := (cells at: 1) name.
		Checkpoint reach: #read.
		process value ].
	RuntimeDiagnostics collectGarbage.
	self assert: 'inner2' equals: read.
	self assert: 'inner2' equals: (cells at: 1) name
]

{ #category : #'tests - transactions' }
ProcessNameTest >> testANameGivenInADiscardedAttemptStays [
	"The attempt that gave the name meets another process's write and is discarded. The next one gives none, and finds
	the name of the first (§4.9)."
	| cells var answer |
	cells := SharedStorage size: 2 initial: 0.
	self runSchedule: (ProcessNameTest script: #nameOfADiscardedAttempt) during: [ | process |
		process := [
			Processor activeProcess name: 'before'.
			Transaction atomic: [ | seen |
				seen := Processor activeProcess name.
				(cells at: 1) = 0 ifTrue: [
					Processor activeProcess name: 'first'.
					Checkpoint reach: #named ].
				cells at: 2 put: 1.
				seen ] ] future.
		Checkpoint await: #named.
		cells at: 1 put: 1.
		Checkpoint reach: #read.
		answer := process value ].
	self assert: 'first' equals: answer
]

{ #category : #'tests - transactions' }
ProcessNameTest >> testTheMembersOfAFamilyKeepTheirNamesAfterTheCommit [
	| processes |
	processes := Transaction atomic: [
		#(1 2 3) parallelCollect: [ :each |
			Processor activeProcess name: 'member' , each printString.
			Processor activeProcess ] ].
	RuntimeDiagnostics collectGarbage.
	self assert: { 'member1'. 'member2'. 'member3' } equals: (processes collect: [ :each | each name ]) asArray
]

{ #category : #'tests - what is a name' }
ProcessNameTest >> testAStringUnderConstructionIsNoName [
	"Not even where its bytes are text. Completed, it is one."
	| answers |
	answers := [ | process text |
		process := Processor activeProcess.
		process name: 'before'.
		text := ProcessNameTest string: #[97 98 99].
		{ ProcessNameTest errorOfNaming: text.
		ProcessNameTest errorOfNaming: (ProcessNameTest string: #[255]).
		ProcessNameTest errorOfNaming: (String basicNew: 0).
		process name.
		ProcessNameTest errorOfNaming: text complete.
		process name } asReadOnlyCopy ] future value.
	self
		assert: { InvalidArgument. InvalidArgument. InvalidArgument. 'before'. nil. 'abc' } asReadOnlyCopy
		equals: answers
]

{ #category : #'tests - what is a name' }
ProcessNameTest >> testAnythingElseIsNoName [
	| answers |
	answers := [
		Processor activeProcess name: 'before'.
		(({ #abc. #[97 98]. $a. 3. nil. OrderedCollection new. {} }
			collect: [ :each | ProcessNameTest errorOfNaming: each ])
				copyWith: Processor activeProcess name) asReadOnlyCopy ] future value.
	self assert: 8 equals: answers size.
	1 to: 7 do: [ :index | self assert: InvalidArgument equals: (answers at: index) ].
	self assert: 'before' equals: answers last
]

{ #category : #'tests - what is a name' }
ProcessNameTest >> testOnlyTheProcessItselfGivesItsName [
	"OwnershipError, whatever the name is, and nothing changes."
	| process |
	process := [ Processor activeProcess name: 'other'; yourself ] future value.
	self should: [ process name: 'renamed' ] raise: OwnershipError.
	self should: [ process name: 3 ] raise: OwnershipError.
	self assert: 'other' equals: process name
]

{ #category : #'tests - what is a name' }
ProcessNameTest >> testACompletedStringHoldsText [
	"No way to complete a String keeps bytes that are no UTF-8, in a transaction neither."
	| text |
	self should: [ (ProcessNameTest string: #[255]) complete ] raise: ValueConstructionError.
	self should: [ (ProcessNameTest string: #[195]) complete ] raise: ValueConstructionError.
	self should: [ (ProcessNameTest string: #[237 160 128]) complete ] raise: ValueConstructionError.
	self
		should: [ Transaction atomic: [ (ProcessNameTest string: #[255]) complete ] ]
		raise: ValueConstructionError.
	text := (ProcessNameTest string: #[195 182]) complete.
	self assert: 'ö' equals: ([ Processor activeProcess name: text. Processor activeProcess name ] future value)
]

{ #category : #'tests - what is a name' }
ProcessNameTest >> testTheProcessesAreListedWhateverOneCallsItself [
	"RuntimeDiagnostics processes answers for every process, and lists the one whose name was refused with its old one.
	A process that another worker has just taken up can be without a name in one answer, so the test looks again."
	| gate process listed |
	gate := SharedStorage size: 1 initial: 0.
	process := [
		Processor activeProcess name: 'listed'.
		ProcessNameTest errorOfNaming: (ProcessNameTest string: #[255 200]).
		gate at: 1 put: 1.
		[ (gate at: 1) = 2 ] whileFalse: [ Processor yield ] ] future.
	[ (gate at: 1) = 1 ] whileFalse: [ Processor yield ].
	listed := [
		(1 to: 1000) anySatisfy: [ :look |
			Processor yield.
			RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'listed' ] ] ] ensure: [ gate at: 1 put: 2 ].
	process value.
	self assert: listed
]

{ #category : #tests }
ProcessNameTest >> testAProcessWithoutANamePrints [
	self assert: 'a Process' equals: [ Processor activeProcess printString ] future value.
	self assert: 'a Process(import)' equals: [ Processor activeProcess name: 'import'. Processor activeProcess printString ] future value
]
