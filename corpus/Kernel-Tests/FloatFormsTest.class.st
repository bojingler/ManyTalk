"Zero and a Float of a magnitude above 2 ** -127 and below 2 ** 129 lie in the reference itself, the others
are objects (D276). Which one it is, a program cannot tell: both forms are values with the same protocol,
each Float has one of them, and the two meet in arithmetic, in collections, in transactions and in
whatever copies a value. The Floats here lie on both sides of the two borders."
Class {
	#name : #FloatFormsTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
FloatFormsTest class >> floatOf: aPattern [
	"The Float of 64 bits."
	| bytes |
	bytes := ByteBuffer new: 8.
	1 to: 8 do: [ :i | bytes at: i put: ((aPattern bitShift: (i - 8) * 8) bitAnd: 255) ].
	^ Float fromIeeeBytes: bytes asByteArray
]

{ #category : #support }
FloatFormsTest class >> again: aFloat [
	"The same number, made once more."
	^ Float fromIeeeBytes: aFloat ieeeBytes
]

{ #category : #support }
FloatFormsTest >> floats [
	"Four on each side of 2 ** -127 and of 2 ** 129, and the ends of the range, in the order of their size."
	| borders |
	borders := { 16r3800000000000000. 16r4800000000000000 } inject: #() into: [ :all :bits |
		all , ((-2 to: 1) collect: [ :i | self class floatOf: bits + i ]) asArray ].
	^ ({ 0.0. 5e-324. Float fminNormalized } , borders , { Float fmax. Float infinity }) asArray
]

{ #category : #support }
FloatFormsTest >> signed [
	"The negative ones too, and nan: each another number, but for the two zeros."
	^ (self floats collect: [ :each | each negated ]) reversed asArray , self floats , { Float nan }
]

{ #category : #tests }
FloatFormsTest >> testTheBordersLieWhereTheyAreSaidTo [
	self assert: (2 raisedTo: 129) equals: (self class floatOf: 16r4800000000000000).
	self assert: (1 / (2 raisedTo: 127)) equals: (self class floatOf: 16r3800000000000000)
]

{ #category : #tests }
FloatFormsTest >> testEachIsItselfAndNoOther [
	| floats |
	floats := self signed.
	floats withIndexDo: [ :a :i |
		floats withIndexDo: [ :b :k |
			| same |
			same := self class again: b.
			self assert: i = k equals: a == same.
			self assert: i ~= k equals: a ~~ same.
			self assert: (i = k or: [ a isZero and: [ b isZero ] ]) equals: a = same.
			a = same ifTrue: [ self assert: a hash equals: same hash ].
			self assert: i = k equals: (#(a) collect: [ :each | a ]) asLiteralArray == (#(b) collect: [ :each | same ]) asLiteralArray ] ]
]

{ #category : #tests }
FloatFormsTest >> testTheOrderCrossesTheBorders [
	| floats |
	floats := self floats.
	floats withIndexDo: [ :a :i |
		floats withIndexDo: [ :b :k |
			self assert: i < k equals: a < b.
			self assert: i <= k equals: a <= b.
			self assert: i > k equals: a > b.
			self assert: i >= k equals: a >= b.
			self assert: i < k equals: b negated < a negated.
			self assert: a negated <= b.
			self assert: a < Float nan.
			self deny: Float nan <= a ] ]
]

{ #category : #tests }
FloatFormsTest >> testArithmeticCrossesTheBorders [
	| large small |
	large := 2.0 raisedTo: 128.
	small := 1.0 / (2.0 raisedTo: 126).
	self assert: (2 raisedTo: 129) equals: large + large.
	self assert: large == (large + large - large).
	self assert: large == (large * 2 / 2).
	self assert: (1 / (2 raisedTo: 127)) equals: small / 2.0.
	self assert: small == (small / 2.0 * 2.0).
	self assert: 1.0 == (large * 4.0 / (large * 4.0)).
	self assert: 0.0 == (large * 4.0 - (large * 4.0)).
	self assert: (0.0 / -3.0) isNegativeZero.
	self assert: Float infinity == (1.0 / 0.0).
	self assert: (0.0 / 0.0) == Float nan.
	self assert: 0.0 == (5e-324 / 2.0).
	self assert: 9007199254740993 > 9007199254740992.0.
	self assert: 9007199254740993 + 0.0 == 9007199254740992.0
]

{ #category : #tests }
FloatFormsTest >> testCollectionsFindBothForms [
	| floats set identities dictionary |
	floats := self signed.
	set := Set new.
	identities := IdentitySet new.
	dictionary := Dictionary new.
	floats withIndexDo: [ :each :i |
		set add: each.
		identities add: each.
		dictionary at: each put: i ].
	"0.0 = -0.0."
	self assert: floats size - 1 equals: set size.
	self assert: floats size - 1 equals: dictionary size.
	self assert: floats size equals: identities size.
	floats withIndexDo: [ :each :i |
		| same |
		same := self class again: each.
		self assert: (set includes: same).
		self assert: (identities includes: same).
		each isZero ifFalse: [ self assert: i equals: (dictionary at: same) ] ].
	self assert: (Set with: (2 raisedTo: 129)) equals: (Set with: (2.0 raisedTo: 129))
]

{ #category : #tests }
FloatFormsTest >> testReflectionSeesOneForm [
	self signed do: [ :each |
		| bits |
		self assert: Float equals: each class.
		self assert: 1 equals: each basicSize.
		self assert: each copy == each.
		self assert: each deepCopy == each.
		self assert: each isReadOnly.
		self assert: each hash equals: each identityHash.
		bits := each ieeeBytes inject: 0 into: [ :sum :byte | sum * 256 + byte ].
		"The word, where a SmallInteger holds it."
		bits <= SmallInteger maxVal
			ifTrue: [ self assert: bits equals: (each basicAt: 1) ].
		self should: [ each basicAt: 2 ] raise: SubscriptOutOfBounds.
		self should: [ each basicAt: 1 put: 0 ] raise: ImmutableError.
		self should: [ each basicResize: 0 ] raise: ImmutableError.
		self should: [ each instVarAt: 1 ] raise: SubscriptOutOfBounds.
		self should: [ (WeakArray new: 1) at: 1 put: each ] raise: InvalidArgument ].
	self assert: #words equals: Float instanceShape
]

{ #category : #tests }
FloatFormsTest >> testTheyGoWhereverValuesGo [
	"Through a region, a shared storage, a transaction that commits and one that doesn't, a process and a
	collection of the garbage."
	| floats region held storage answer |
	floats := self signed asReadOnlyCopy.
	region := OwnedRegion create.
	held := region allocateDuring: [ Array withAll: floats ].
	storage := SharedStorage size: floats size initial: nil.
	Transaction atomic: [ floats withIndexDo: [ :each :i | storage at: i put: each ] ].
	[ Transaction atomic: [
		floats withIndexDo: [ :each :i | storage at: i put: each * 3.0 ].
		Error signal: 'undo' ] ] on: Error do: [ :e | e return: nil ].
	RuntimeDiagnostics collectGarbage.
	answer := [ (floats collect: [ :each | each ]) asArray asReadOnlyCopy ] future value.
	floats withIndexDo: [ :each :i |
		self assert: each == (held at: i).
		self assert: each == (storage at: i).
		self assert: each == (answer at: i) ]
]

{ #category : #tests }
FloatFormsTest >> testAUnitCarriesThem [
	"A walk from the unit's root decides what goes along, and one over the stack what has to be cleared (§4.17)."
	| floats receiver answer |
	floats := self signed asReadOnlyCopy.
	receiver := TransferReceiver new.
	[
		| region payload |
		region := OwnedRegion create.
		payload := region allocateDuring: [ { Array withAll: floats. Dictionary new. WeakArray new: 2 } ].
		region allocateDuring: [ floats do: [ :each | (payload at: 2) at: each put: each ] ].
		(payload at: 3) at: 1 put: (payload at: 1).
		TransferResult root: payload unit: (TransferUnit define: region) ] futureTransferTo: receiver.
	answer := receiver claim.
	self assert: (answer at: 1) == ((answer at: 3) at: 1).
	floats withIndexDo: [ :each :i |
		self assert: each == ((answer at: 1) at: i).
		self assert: each = ((answer at: 2) at: each) ]
]

{ #category : #tests }
FloatFormsTest >> testWhatAWeakReferenceBesideAUnitLeadsTo [
	"The sender's weak reference designates what nothing holds: whether it stays is decided by what that leads to
	(§4.17)."
	| floats weak region root |
	floats := self signed asReadOnlyCopy.
	weak := WeakArray with: (Array withAll: floats).
	region := OwnedRegion create.
	root := region allocateDuring: [ Array withAll: floats ].
	(Actor spawn: OrderedCollection) reference
		send: #add:
		with: (TransferArgument root: root unit: (TransferUnit define: region)).
	self should: [ root at: 1 ] raise: OwnershipError.
	(weak at: 1) ifNotNil: [ :array |
		floats withIndexDo: [ :each :i | self assert: each == (array at: i) ] ]
]

{ #category : #tests }
FloatFormsTest >> testAChangedLayoutKeepsThem [
	"§28.3: every instance gets a variable before those that it has."
	| names floats class objects |
	floats := self signed.
	names := (1 to: floats size) collect: [ :i | ('v' , i printString) asSymbol ].
	class := Behavior primDefine: {
		#name -> ('FloatForms' , (Array new: 1) identityHash printString) asSymbol.
		#superclass -> #IdentityObject.
		#instVars -> names asArray.
		#category -> #'Float-Forms'.
		#package -> #'Float-Forms' }.
	objects := ((1 to: 20) collect: [ :n | class new ]) asArray.
	objects do: [ :each | floats withIndexDo: [ :float :i | each instVarAt: i put: float ] ].
	Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { class. { #before } , names asArray } } }.
	objects do: [ :each |
		self assert: nil equals: (each instVarAt: 1).
		floats withIndexDo: [ :float :i | self assert: float == (each instVarAt: i + 1) ] ]
]

{ #category : #support }
FloatFormsTest >> sends [
	"Each operation whose code looks for two Floats first, sent from a place of its own."
	^ {
		#+ -> [ :a :b | a + b ].
		#- -> [ :a :b | a - b ].
		#* -> [ :a :b | a * b ].
		#/ -> [ :a :b | a / b ].
		#< -> [ :a :b | a < b ].
		#> -> [ :a :b | a > b ].
		#<= -> [ :a :b | a <= b ].
		#>= -> [ :a :b | a >= b ].
		#= -> [ :a :b | a = b ].
		#~= -> [ :a :b | a ~= b ] }
]

{ #category : #tests }
FloatFormsTest >> testEveryWayToSendAnswersTheSame [
	"perform: always asks the method. The integers are those around the last of which each is a Float."
	| numbers |
	numbers := self signed , { 1.5. -2.25. 0. 1. -3. 1 / 3. 2.5s1. SmallInteger maxVal. SmallInteger minVal. SmallInteger maxVal + 1 }
		, ((-2 to: 2) collect: [ :i | (2 raisedTo: 53) + i ]) asArray , ((-2 to: 2) collect: [ :i | i - (2 raisedTo: 53) ]) asArray.
	self sends do: [ :each |
		numbers do: [ :a |
			numbers do: [ :b |
				(a isFloat or: [ b isFloat ]) ifTrue: [
					| sent asked |
					sent := each value value: a value: b.
					asked := a perform: each key with: b.
					self assert: sent == asked description: a printString , ' ' , each key , ' ' , b printString ] ] ] ]
]

{ #category : #tests }
FloatFormsTest >> testAnIntegerIsComparedExactly [
	"2 ** 53 + 1 is no Float. The one nearest to it is 2 ** 53."
	| float integer |
	float := (2 raisedTo: 53) asFloat.
	integer := (2 raisedTo: 53) + 1.
	self assert: float equals: integer asFloat.
	self deny: float = integer.
	self assert: float ~= integer.
	self assert: float < integer.
	self deny: float >= integer.
	self assert: integer > float.
	self deny: integer negated >= float negated.
	self assert: float equals: integer + 0.0
]

{ #category : #tests }
FloatFormsTest >> testWhatIsNoNumberIsStillAsked [
	"A stand-in gets each message that it got before, as the receiver and as the argument."
	| other |
	other := RemoteStandIn for: RemoteStandInFixture oid: #[7 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7.
	{ 1.5. self class floatOf: 16r4800000000000000 } do: [ :float |
		(self sends first: 8) do: [ :each |
			| var told |
			told := each value value: other value: float.
			self assert: each key equals: (told at: 1).
			self assert: (told at: 2) first == float.
			told := each value value: float value: other.
			self assert: #adaptToFloat:andSend: equals: (told at: 1).
			self assert: (told at: 2) first == float.
			self assert: each key equals: (told at: 2) last ].
		self deny: float = other.
		self assert: float ~= other ].
	self should: [ 1.5 + nil ] raise: MessageNotUnderstood.
	self should: [ 1.5 < 'a' ] raise: MessageNotUnderstood.
	self deny: 1.5 = $a
]

{ #category : #tests }
FloatFormsTest >> testNoOtherClassHasAFloatsForm [
	"§1.8: so nothing but the kernel says what two Floats answer."
	self
		should: [ Behavior primDefine: {
			#name -> #FloatOfMyOwn.
			#superclass -> #Float.
			#instVars -> #().
			#category -> #'Float-Forms'.
			#package -> #'Float-Forms' } ]
		raise: InvalidDeclaration
]

{ #category : #tests }
FloatFormsTest >> testALiteralHasTheFormOfItsNumber [
	self assert: 1.5 == (3 / 2) asFloat.
	self assert: 1.0e300 == (10 raisedTo: 300) asFloat.
	self assert: #(0.5 1.0e-300) == { 1 / 2.0. 1 / 1.0e300 } asLiteralArray.
	self floats do: [ :each |
		each isFinite ifTrue: [ self assert: each == (Compiler evaluate: each printString) ] ]
]
