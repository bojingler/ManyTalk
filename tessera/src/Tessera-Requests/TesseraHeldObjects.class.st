"I find the identity objects that a value holds, class side only: in its own fields and in those of every value it holds (Foundation §1.4: a value may contain references to identity objects, and does not make them immutable). Object >> isDeeplyImmutable and its siblings ask me, since a value is as immutable as what it holds (TESSERA §1.1.3, 'every object it references is deeply immutable'). Almost every value holds none, which the runtime tells at once (RuntimeDiagnostics isReferenceFree:)."
Class {
	#name : #TesseraHeldObjects,
	#superclass : #IdentityObject,
	#category : 'Tessera-Requests'
}

{ #category : #walking }
TesseraHeldObjects class >> of: aValue [
	"The identity objects, stand-ins among them, that aValue holds, each once, in the order met. A value that is held many times is looked into once."
	| found met waiting |
	(RuntimeDiagnostics isReferenceFree: aValue) ifTrue: [ ^ #() ].
	found := OrderedCollection new.
	met := IdentitySet new.
	waiting := OrderedCollection with: aValue.
	[ waiting isEmpty ] whileFalse: [
		(self slotsOf: waiting removeFirst) do: [ :each |
			((RuntimeDiagnostics isReferenceFree: each) or: [ met includes: each ]) ifFalse: [
				met add: each.
				((Behavior isValueClass: (Behavior classOf: each)) ifTrue: [ waiting ] ifFalse: [ found ]) addLast: each ] ] ].
	^ found asArray
]

{ #category : #walking }
TesseraHeldObjects class >> slotsOf: aValue [
	"What the fields of aValue hold, and its indexed slots if it has any. Read by number: only values come here (of:), and a value class gets other fields as a new version alone, which leaves the values that exist as they are (Foundation §28.3)."
	| named indexed |
	named := (1 to: (Behavior allInstanceVariableNamesOf: (Behavior classOf: aValue)) size) collect: [ :i | aValue instVarAt: i ].
	indexed := (1 to: aValue basicSize) collect: [ :i | aValue basicAt: i ].
	^ named asArray , indexed asArray
]
