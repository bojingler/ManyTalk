"I let a Task of a machine's process trust and show what the machine does (TM7's slice 7g). A trust object belongs to one Task, and one alone keeps the machine's record (TesseraTrustStore). In a node's process that is the loop's; the server of its callers runs in a Task of its own, over connections and a trust of its own.

I am the loop's end. ends answers what the Task is made from, values and references alone, and the class makes the Task's end of it (task:suite:). step, once in each of the loop's passes, hands over whatever changed since: the floor, the machine's credential and those of the authority. Two queues and a cell join us, and the loop never waits on them.

A caller may bring a newer floor than the machine holds. The Task then gives it to the loop, whose trust verifies and records it, and waits until the cell says that a floor of that sequence is held, waitMillis at most: nothing is acted on that the machine would not hold after a stop. Without that word the opening is refused, and the caller comes again.

The Task's end is a TesseraMachineTrust whose recorder does this, with the block that takes what the loop handed over, for the Task to value in each pass. What the loop handed over before it recorded a floor that the Task met may be refused under that floor; the Task passes it over, since the loop hands over what it holds now in its next pass. The Task counts what it has taken, so that the loop knows when the machine's last key pair is out of use there (isTaken; slice 7h).

A process whose loop goes on while the Task that serves its callers has ended looks well to its group and serves nobody: the loop's end watches the Task (watch:), and a Task's failure becomes the failure of the pass, and so of the process."
Class {
	#name : #TesseraSharedTrust,
	#superclass : #IdentityObject,
	#instVars : [ 'trust', 'given', 'met', 'held', 'told', 'tasks', 'handed' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraSharedTrust class >> of: aTrust [
	"The loop's end over aTrust, which holds a credential."
	^ self new setTrust: aTrust
]

{ #category : #'instance creation' }
TesseraSharedTrust class >> task: someEnds suite: aSuite [
	"The Task's end of what ends answered: { the trust, over aSuite. the block to value in each pass }."
	| given met held trust var count |
	given := SharedQueue on: (someEnds at: 2).
	met := SharedQueue on: (someEnds at: 3).
	held := someEnds at: 4.
	trust := TesseraMachineTrust suite: aSuite facts: someEnds first.
	trust recorder: [ :installed | installed first == #floor ifTrue: [ self hand: installed to: met until: held ] ].
	count := 0.
	^ { trust. [ [ given isEmpty ] whileFalse: [
		count := count + 1.
		[ trust takeFacts: given next.
		held at: 2 put: count ] on: TesseraTrustRefused do: [ :e | e return: nil ] ] ] }
]

{ #category : #bounds }
TesseraSharedTrust class >> waitMillis [
	"How long the Task waits for the loop to record a floor: many of its passes, and well below an opening deadline."
	^ 2000
]

{ #category : #private }
TesseraSharedTrust class >> hand: installed to: aQueue until: aStorage [
	"In the Task: { #floor. its signed issuer. the signed floor } is about to be held here; give it to the loop where the machine does not hold one as new, and wait for it."
	| sequence deadline |
	sequence := (TesseraFloor fromSigned: (installed at: 3)) sequence.
	(aStorage at: 1) >= sequence ifTrue: [ ^ self ].
	aQueue isEmpty ifTrue: [ aQueue nextPut: { installed at: 2. installed at: 3 } asReadOnlyCopy ].
	deadline := SystemClock monotonicMillis + self waitMillis.
	[ (aStorage at: 1) >= sequence ] whileFalse: [
		SystemClock monotonicMillis >= deadline ifTrue: [ ^ TesseraTrustRefused new signal: 'a floor that this machine has not recorded yet' ].
		SystemClock sleepMillis: 1 ]
]

{ #category : #accessing }
TesseraSharedTrust >> ends [
	"What the Task's end is made from: { what the machine trusts and shows now. the queue of what changes. the queue of floors that the Task met. the cells with the sequence of the floor that the machine holds, and the number of the last hand-over that the Task has taken }."
	^ { told. given reference. met reference. held } asReadOnlyCopy
]

{ #category : #initialization }
TesseraSharedTrust >> setTrust: aTrust [
	trust := aTrust.
	given := SharedQueue new: 1.
	met := SharedQueue new: 1.
	held := SharedStorage size: 2 initial: 0.
	held at: 1 put: trust floor sequence.
	handed := 0.
	told := trust facts.
	tasks := #()
]

{ #category : #sharing }
TesseraSharedTrust >> step [
	"Take a floor that the Task met, which my trust judges as from any other source, and hand the Task what changed since the last time. The failure of a Task that I watch is mine."
	| now |
	self lookAtTasks.
	met isEmpty ifFalse: [ | brought |
		brought := met next.
		[ trust meetFloor: (brought at: 2) issuer: (trust issuerFrom: brought first) ] on: TesseraTrustRefused do: [ :e | e return: nil ] ].
	held at: 1 put: trust floor sequence.
	given isEmpty ifFalse: [ ^ self ].
	now := trust facts.
	((6 to: 9) allSatisfy: [ :i | (now at: i) = (told at: i) ]) ifTrue: [ ^ self ].
	told := now.
	handed := handed + 1.
	given nextPut: now
]

{ #category : #sharing }
TesseraSharedTrust >> watch: aTask [
	"aTask serves this machine's callers beside the loop: where it fails, so does my next step."
	tasks := tasks , { aTask }
]

{ #category : #private }
TesseraSharedTrust >> lookAtTasks [
	"A Task that ended is watched no longer; its failure is signalled here."
	| ended |
	ended := tasks reject: [ :each | each observation isPending ].
	ended isEmpty ifTrue: [ ^ self ].
	tasks := tasks reject: [ :each | ended includes: each ].
	ended do: [ :each | each value ]
]

{ #category : #sharing }
TesseraSharedTrust >> isTaken [
	"Whether the Task shows the machine's present credential: it uses the key pair of no earlier one (TesseraCredentialKeeper destroyWhen:; slice 7h). What it passed over it has not taken, though nothing is in the queue any more."
	^ (held at: 2) = handed and: [ (told at: 7) = trust credential signed ]
]
