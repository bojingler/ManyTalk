"I am one recovery lineage of a deployment as its identity authority records it (TESSERA §6.4.3, §6.4.4; TM9's slice 9a2): my number; the restore-fencing mechanisms declared for me; my serving epoch; my groups, each { number. the machines of its voters. nil, or { lineage. group. digest } of the registered backup it starts from }; my leases' duration in microseconds; whether my baseline is declared (isDeclared), as the first lineage's is from its genesis; and, once I am fenced, my fence S_fence, the lineage that takes my place, the reading at which the last lease I gave can no longer be in force (guardEndsAt, nil where I gave none), and whether my body is given up.

I am a value: withBaseline, fencedAt:guardEndsAt:by: and withoutBody answer the lineage I become. A fence is never taken back, so nothing answers me without it. What may become of me when is TesseraLineages' to say."
Class {
	#name : #TesseraLineage,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #number, #mechanisms, #epoch, #groups, #lease, #declared, #fence, #successor, #guardEnd, #bodyGone ],
	#equalityKey : [ #number, #mechanisms, #epoch, #groups, #lease, #declared, #fence, #successor, #guardEnd, #bodyGone ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraLineage class >> number: aNumber mechanisms: someNumbers epoch: anEpoch groups: someGroups lease: aDurationMicros declared: aBoolean [
	^ self basicNew setNumber: aNumber mechanisms: someNumbers epoch: anEpoch groups: someGroups lease: aDurationMicros declared: aBoolean fence: nil successor: nil guardEnd: nil bodyGone: false; complete
]

{ #category : #accessing }
TesseraLineage >> epoch [
	"The serving epoch at which my groups serve (§6.4.3)."
	^ epoch
]

{ #category : #accessing }
TesseraLineage >> fence [
	"S_fence, the highest session ID issued in me or before me; nil while I am not fenced."
	^ fence
]

{ #category : #accessing }
TesseraLineage >> groupNumbered: aNumber [
	"My group of that number, { number. machines. backup or nil }, or nil."
	^ groups detect: [ :each | each first = aNumber ] ifNone: [ nil ]
]

{ #category : #accessing }
TesseraLineage >> groups [
	^ groups
]

{ #category : #accessing }
TesseraLineage >> guardEndsAt [
	^ guardEnd
]

{ #category : #testing }
TesseraLineage >> hasBody [
	"Whether what my voters retained may still be read: until the deployment gives it up (§6.4.3, 'Giving the body up')."
	^ bodyGone not
]

{ #category : #testing }
TesseraLineage >> isDeclared [
	"Whether my baseline was declared, so that I was in service, and am while I am not fenced."
	^ declared
]

{ #category : #testing }
TesseraLineage >> isFenced [
	^ fence notNil
]

{ #category : #accessing }
TesseraLineage >> lease [
	^ lease
]

{ #category : #accessing }
TesseraLineage >> mechanisms [
	^ mechanisms
]

{ #category : #accessing }
TesseraLineage >> number [
	^ number
]

{ #category : #accessing }
TesseraLineage >> places [
	"{ group. machine } of each voter, group by group in the order my groups were given."
	| found |
	found := OrderedCollection new.
	groups do: [ :group | (group at: 2) do: [ :machine | found add: { group first. machine } asReadOnlyCopy ] ].
	^ found asArray
]

{ #category : #accessing }
TesseraLineage >> successor [
	"The number of the lineage for which I was fenced, or nil."
	^ successor
]

{ #category : #changing }
TesseraLineage >> withBaseline [
	^ self withFence: fence successor: successor guardEnd: guardEnd declared: true bodyGone: bodyGone
]

{ #category : #changing }
TesseraLineage >> withGroup: aNumber from: anOrigin [
	"I with my group aNumber beginning from anOrigin, { lineage. group. digest of the backup }."
	| others |
	others := (groups collect: [ :each | each first = aNumber ifTrue: [ { each first. each at: 2. anOrigin } asReadOnlyCopy ] ifFalse: [ each ] ]) asArray asReadOnlyCopy.
	^ self class basicNew setNumber: number mechanisms: mechanisms epoch: epoch groups: others lease: lease declared: declared fence: fence successor: successor guardEnd: guardEnd bodyGone: bodyGone; complete
]

{ #category : #changing }
TesseraLineage >> fencedAt: aSession guardEndsAt: aReadingOrNil by: aNumber [
	^ self withFence: aSession successor: aNumber guardEnd: aReadingOrNil declared: declared bodyGone: bodyGone
]

{ #category : #changing }
TesseraLineage >> withoutBody [
	^ self withFence: fence successor: successor guardEnd: guardEnd declared: declared bodyGone: true
]

{ #category : #changing }
TesseraLineage >> withFence: aSession successor: aNumber guardEnd: aReading declared: aBoolean bodyGone: anotherBoolean [
	^ self class basicNew setNumber: number mechanisms: mechanisms epoch: epoch groups: groups lease: lease declared: aBoolean fence: aSession successor: aNumber guardEnd: aReading bodyGone: anotherBoolean; complete
]

{ #category : #initialization }
TesseraLineage >> setNumber: aNumber mechanisms: someNumbers epoch: anEpoch groups: someGroups lease: aDurationMicros declared: aBoolean fence: aSession successor: anotherNumber guardEnd: aReading bodyGone: anotherBoolean [
	number := aNumber.
	mechanisms := someNumbers.
	epoch := anEpoch.
	groups := someGroups.
	lease := aDurationMicros.
	declared := aBoolean.
	fence := aSession.
	successor := anotherNumber.
	guardEnd := aReading.
	bodyGone := anotherBoolean
]
