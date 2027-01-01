"My instances run while the test puts my variables into another order, takes some away or renames them. run: answers everything that it has read, so a change that no program can notice leaves its answer as it is."
Class {
	#name : #Renumbered,
	#superclass : #IdentityObject,
	#instVars : [ 'a', 'b', 'c', 'd', 'e' ],
	#category : 'Renumbered'
}

{ #category : #changing }
Renumbered class >> change: anInteger [
	"Makes the change with this number, one of those that the test has given, and answers anInteger."
	<primitive: #renumberingTestChange>
	^ self error: 'no change was made'
]

{ #category : #accessing }
Renumbered >> a [
	^ a
]

{ #category : #accessing }
Renumbered >> b [
	^ b
]

{ #category : #accessing }
Renumbered >> b: anObject [
	b := anObject
]

{ #category : #accessing }
Renumbered >> storeB: anObject [
	"The store answers what it has stored."
	^ b := anObject
]

{ #category : #initialization }
Renumbered >> fill [
	a := 1. b := 2. c := 3. d := 4. e := 5
]

{ #category : #running }
Renumbered >> deep: anInteger change: aBlock [
	"The change is made at the bottom, and each activation above it goes on afterwards."
	| before below |
	before := a + b.
	below := anInteger = 0
		ifTrue: [ aBlock value: 0 ]
		ifFalse: [ self deep: anInteger - 1 change: aBlock ].
	c := c + 1.
	^ before + below + c + (d * e)
]

{ #category : #running }
Renumbered >> blocks [
	"Blocks that read, store and go three levels down, one of them made in a loop that keeps its variables."
	| kept |
	kept := OrderedCollection new.
	kept add: [ a := a + 1. a ].
	kept add: [ [ [ b := b + 2. c + b ] value ] value ].
	1 to: 3 do: [ :i | | var cell | cell := d. kept add: [ cell := cell + i + e. cell ] ].
	^ kept
]

{ #category : #running }
Renumbered >> readersAndWriters [
	"A block for each variable that answers it, and one that stores into it."
	^ { { [ a ]. [ b ]. [ c ]. [ d ]. [ e ] }.
		{ [ :new | a := new ]. [ :new | b := new ]. [ :new | c := new ]. [ :new | d := new ]. [ :new | e := new ] } }
]

{ #category : #running }
Renumbered >> run: aBlock [
	| log kept |
	log := OrderedCollection new.
	kept := OrderedCollection new.
	1 to: 40 do: [ :i | | var t |
		t := a + i.
		b := b + 1.
		kept add: [ t := t + c. d := d + 1. t + d ].
		i \\ 10 = 0 ifTrue: [ aBlock value: i. e := e + t ].
		log add: self sum; add: t ].
	[ a < 50 ] whileTrue: [
		a := a + 7.
		aBlock value: a.
		kept add: [ [ [ a + b ] value + c ] value ] ].
	kept do: [ :each | log add: each value ].
	log add: (self deep: 5 change: aBlock).
	[ c := c + 1. aBlock value: c. c := c + d ] ensure: [ log add: c ].
	#(3 1 2) asSortedCollection: [ :x :y | (aBlock value: x) * a <= (y * a) ].
	log add: self sum.
	^ log asArray
]

{ #category : #running }
Renumbered >> sum [
	^ ((((a * 10) + b) * 10 + c) * 10 + d) * 10 + e
]

{ #category : #running }
Renumbered >> warm: anInteger [
	"Long enough for compiled code."
	| var total |
	total := 0.
	1 to: anInteger do: [ :i | b := i. total := total + self sum + a \\ 1000003 ].
	^ total
]

{ #category : #losing }
Renumbered >> losing: aBlock [
	"b goes while I run. I answer what each access to it signals, and the other variables."
	| log |
	log := OrderedCollection new.
	log add: a + b + c.
	aBlock value.
	log add: ([ b ] on: FieldRemoved do: [ :error | error return: error messageText ]).
	log add: ([ b := self halted. 0 ] on: FieldRemoved do: [ :error | error return: #refused ]).
	log add: ([ (b := 9) + 1 ] on: FieldRemoved do: [ :error | error return: #refusedToo ]).
	log add: ([ b + a ] on: Error do: [ :error | error return: error class name ]).
	a := a + 1.
	c := c + a.
	log add: a; add: c; add: d; add: e.
	^ log asArray
]

{ #category : #losing }
Renumbered >> halted [
	^ 9
]
