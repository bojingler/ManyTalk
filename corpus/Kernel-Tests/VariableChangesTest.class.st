"Tests of VariableChanges (ADR-021 C.4, D274): what a header does to a class's variables, and the sentences that
say so, which the tools and the browser show as they are."
Class {
	#name : #VariableChangesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
VariableChangesTest >> from: old to: new renamed: pairs [
	^ VariableChanges of: #Account from: old to: new renamed: pairs
]

{ #category : #support }
VariableChangesTest >> reportOf: changes in: counts [
	^ (changes objects: counts held: nil users: #() methods: #()) report
]

{ #category : #tests }
VariableChangesTest >> testWhatAHeaderDoes [
	| check |
	check := [ :old :new :pairs :expected |
		| changes |
		changes := self from: old to: new renamed: pairs.
		self assert: expected equals: { changes removed asArray. changes added asArray. changes isMoved. changes isOpen } ].
	check value: #(#a #b) value: #(#a #b #c) value: nil value: { #() asArray. #(#c) asArray. false. false }.
	check value: #(#a #b) value: #(#c #a #b) value: nil value: { #() asArray. #(#c) asArray. false. false }.
	check value: #(#a #b) value: #(#b) value: nil value: { #(#a) asArray. #() asArray. false. false }.
	check value: #(#a #b #c) value: #(#c #b) value: nil value: { #(#a) asArray. #() asArray. true. false }.
	check value: #(#a #b) value: #(#b #a) value: nil value: { #() asArray. #() asArray. true. false }.
	check value: #(#a #b) value: #(#a #c) value: nil value: { #(#b) asArray. #(#c) asArray. false. true }.
	check value: #(#a #b) value: #(#a #c) value: #() value: { #(#b) asArray. #(#c) asArray. false. false }.
	check value: #(#a #b) value: #(#a #c) value: #(#(#b #c)) value: { #() asArray. #() asArray. false. false }.
	check value: #(#a #b) value: #(#c #a) value: #(#(#b #c)) value: { #() asArray. #() asArray. true. false }
]

{ #category : #tests }
VariableChangesTest >> testWhatHasHappened [
	| alone both |
	alone := { { #Account. 412 } }.
	both := { { #Account. 12400 }. { #Savings. 8 } }.
	{
		{ self from: #(#a) to: #(#a #limit) renamed: nil. alone. '412 objects have the new variable `limit`' }.
		{ self from: #(#a) to: #(#a #limit) renamed: nil. { { #Account. 1 } }. '1 object has the new variable `limit`' }.
		{ self from: #(#a) to: #(#a #b #c) renamed: nil. both. '12,408 objects have the new variables `b` and `c` (12,400 of Account, 8 of Savings)' }.
		{ self from: #(#a) to: #(#a #limit) renamed: nil. #(). '`limit` is new; no object of it exists yet' }.
		{ self from: #(#a #limit) to: #(#a) renamed: nil. alone. '412 objects no longer have `limit`' }.
		{ self from: #(#a #limit) to: #(#a) renamed: nil. { { #Savings. 8 } }. '8 objects no longer have `limit` (8 of Savings)' }.
		{ self from: #(#ceiling) to: #(#limit) renamed: #(#(#ceiling #limit)). alone. '`ceiling` is called `limit` now in 412 objects, and its values stay' }.
		{ self from: #(#a #b) to: #(#x #y) renamed: #(#(#a #x) #(#b #y)). both. '`a` is called `x` now and `b` `y` in 12,408 objects (12,400 of Account, 8 of Savings), and their values stay' }.
		{ self from: #(#a #b) to: #(#b #a) renamed: nil. alone. 'the order of the variables has changed, every value stays; 412 objects have it' }.
		{ self from: #(#a #b #c) to: #(#d #c #x) renamed: #(#(#a #x)). both. '12,408 objects changed (12,400 of Account, 8 of Savings): `d` is new; `b` is gone; `a` is called `x` now, and its values stay; the order of the variables has changed, every value stays' }
	} do: [ :each | self assert: (each at: 3) equals: (self reportOf: (each at: 1) in: (each at: 2)) ]
]

{ #category : #tests }
VariableChangesTest >> testTheMethodsWithTheNewName [
	| changes methods |
	changes := self from: #(#ceiling) to: #(#limit) renamed: #(#(#ceiling #limit)).
	methods := (1 to: 8) collect: [ :each | { #Account. each = 1 ifTrue: [ #class ] ifFalse: [ #instance ]. ('m' , each printString) asSymbol } ].
	self
		assert: '`ceiling` is called `limit` now in 2 objects, and its values stay. Account class>>m1 uses the new name now'
		equals: (changes objects: #(#(#Account 2)) held: nil users: #() methods: (methods copyFrom: 1 to: 1)) report.
	self
		assert: 'Account class>>m1, Account>>m2, Account>>m3, Account>>m4, Account>>m5 and 3 more'
		equals: (VariableChanges textOfMethods: methods)
]

{ #category : #tests }
VariableChangesTest >> testWhatWouldHappen [
	| changes |
	changes := self from: #(#a #b #c) to: #(#d) renamed: #().
	self assert: '`d` comes and holds nil; `a` goes with what it holds; `b` goes with what it holds; `c` goes with what it holds' equals: changes plan.
	self
		assert: '`d` comes and holds nil; `a` goes, and no object has a value in it; `b` goes, and the value that 1 object has in it is gone; `c` goes, and the values that 1,000,412 objects have in it are gone'
		equals: (changes objects: #() held: #(0 1 1000412) users: #() methods: #()) plan.
	self assert: '`a` is called `b`, and its values stay' equals: (self from: #(#a) to: #(#b) renamed: #(#(#a #b))) plan
]
