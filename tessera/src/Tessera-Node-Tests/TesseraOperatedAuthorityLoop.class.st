"I am the identity authority's loop for a test that runs it in a Task of its own and has to act on its records there, or see them (TESSERA §7.10; TM7's slice 7z). Besides my superclass's questions I answer: #order with a machine's name, an operator's order for another key, with the process's milliseconds when it was placed; #records, what the issuer recorded (report); and #revokeAll, after which nobody reaches me any more (revokeAll)."
Class {
	#name : #TesseraOperatedAuthorityLoop,
	#superclass : #TesseraAuthorityLoop,
	#instVars : [ 'toldAt' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraOperatedAuthorityLoop class >> run: anAuthority inbox: anInbox port: aCell [
	"Run a loop of anAuthority in this process until it is stopped, its port on aCell once it listens; its machines enroll over connections, and ops is its operator."
	| loop |
	anAuthority obeying: #('ops').
	loop := self authority: anAuthority home: 1 inbox: anInbox connections: (TesseraConnections trust: anAuthority trust).
	loop enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | Transcript show: line; cr ].
	^ TesseraTestDeployment run: { loop } after: [ aCell at: 1 put: (loop listenOn: 0) ]
]

{ #category : #inbox }
TesseraOperatedAuthorityLoop >> answer: aQuestion [
	| selector cell |
	selector := aQuestion first.
	cell := aQuestion at: 3.
	selector = #order ifTrue: [ | name began |
		began := SystemClock monotonicMillis.
		name := (aQuestion at: 2) first utf8Encoded.
		authority order: name caller: 'ops' utf8Encoded key: name.
		self tellOrdersTo: name.
		^ self reply: began to: cell ].
	selector = #records ifTrue: [ ^ self reply: self report to: cell ].
	selector = #revokeAll ifTrue: [ ^ self reply: self revokeAll to: cell ].
	super answer: aQuestion
]

{ #category : #reporting }
TesseraOperatedAuthorityLoop >> note: anEvent [
	"As my superclass's. Where I told the machines of another floor, in the pass that made it, I keep that floor's sequence and the process's milliseconds (toldOf:)."
	super note: anEvent.
	anEvent first == #told ifTrue: [
		toldAt isNil ifTrue: [ toldAt := OrderedCollection new ].
		toldAt add: { authority issuer floor sequence. SystemClock monotonicMillis } ]
]

{ #category : #reporting }
TesseraOperatedAuthorityLoop >> toldOf: aSequence [
	"The process's milliseconds when I first told the machines of a floor of aSequence or a later one, since an epoch that ends in the same pass makes the next; nil where I have not."
	| first |
	toldAt isNil ifTrue: [ ^ nil ].
	first := toldAt detect: [ :each | each first >= aSequence ] ifNone: [ nil ].
	^ first isNil ifTrue: [ nil ] ifFalse: [ first at: 2 ]
]

{ #category : #reporting }
TesseraOperatedAuthorityLoop >> report [
	"{ the transitions of key rotations, each { machine. the revocations that its floor lists. its floor's sequence. the process's milliseconds when the machines were told of it, or nil }. how many epochs were advanced early. the credentials issued by an enrollment. the machines with a contested mark. the issuer's epoch. the epoch of its floor }, read-only at every level."
	| of |
	of := [ :kind | authority journal records select: [ :each | each first = kind ] ].
	^ {
		((of value: 95) collect: [ :each | | floor |
			floor := TesseraFloor fromSigned: (each at: 7).
			{ each at: 2. floor revoked size. floor sequence. self toldOf: floor sequence } asReadOnlyCopy ]) asArray asReadOnlyCopy.
		((of value: 99) select: [ :each | each at: 4 ]) size.
		((of value: 94) select: [ :each | (each at: 3) = 1 ]) size.
		authority contestedMachines size.
		authority epoch.
		authority issuer floor epoch } asReadOnlyCopy
]

{ #category : #isolating }
TesseraOperatedAuthorityLoop >> revokeAll [
	"First every connection ends and nobody listens, so that nobody hears of what follows; then every credential that stands is revoked, this machine's own too, which no act of an operator does (TesseraIssuingAuthority revoke:caller:key:); then my process ends. The signed floor that says so."
	| signed |
	connections close.
	#('node-1' 'node-2' 'node-3' 'alice' 'authority') do: [ :name |
		(authority issuer standingOf: name utf8Encoded) asArray do: [ :each |
			authority issuer revoke: each first caller: 'ops' utf8Encoded key: each first ] ].
	signed := authority issuer floor signed.
	self crash.
	^ signed
]
