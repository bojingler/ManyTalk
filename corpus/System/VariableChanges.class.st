"I say what a change of a class's own instance variables does to the objects that exist (ADR-021 C.4; spec
§28.3, D274): a tool asks me before it makes the change, and tells of it afterwards, both in the words
that stand here alone. PackageManager makes me, for a Classification and for a CodeChangeResult.

- added, removed — the names of the variables that come and that go; renamed — { old. new } for each that
  only gets another name. isMoved — whether those that stay have another order.
- isOpen — whether variables go and others come, and nobody has said if one of them is the same under
  another name. Then removed has every one that goes by the header, and nothing can be done yet.
- objects — { className. count } for each class at or below the changed one that has objects, the class
  itself first; nil where nobody counted them. Before the change some of them may be garbage.
- held — for each of removed how many objects have something other than nil in it; nil after the change,
  and where nobody counted.
- users — { className. side. selector. variable. why } for each method that has to come along corrected: why is
  nil where it uses a variable that goes, and says what stands in the way where it can't get a new name by
  itself; methods — { className. side. selector } for each one that gets a new name
  in its source, in the same save.

report tells what has happened, plan what would. I am a value of Symbols, Integers, Booleans and read-only Arrays of them, so I
cross every boundary as data."
Class {
	#name : #VariableChanges,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #className, #added, #removed, #renamed, #isMoved, #isOpen, #objects, #held, #users, #methods ],
	#category : 'System'
}

{ #category : #'instance creation' }
VariableChanges class >> of: aClassName from: old to: new renamed: pairsOrNil [
	"The change of the own variables old of the class aClassName to new, where pairsOrNil are the ones
	that only get another name, nil where nobody has said it."
	| pairs left came stays |
	pairs := ((pairsOrNil ifNil: [ #() ]) collect: [ :pair | { (pair at: 1) asSymbol. (pair at: 2) asSymbol } asReadOnlyCopy ]) reject: [ :pair | (pair at: 1) == (pair at: 2) ].
	left := old reject: [ :each | pairs anySatisfy: [ :pair | (pair at: 1) == each ] ].
	came := new reject: [ :each | pairs anySatisfy: [ :pair | (pair at: 2) == each ] ].
	stays := old select: [ :each | (left includes: each) not or: [ came includes: each ] ].
	^ self basicNew
		setClass: aClassName asSymbol
			added: (came reject: [ :each | left includes: each ])
			removed: (left reject: [ :each | came includes: each ])
			renamed: pairs
			moved: (stays collect: [ :each | (pairs detect: [ :pair | (pair at: 1) == each ] ifNone: [ { each. each } ]) at: 2 ]) asArray
				~= (new select: [ :each | (came includes: each) not or: [ left includes: each ] ]) asArray
			open: (pairsOrNil isNil and: [ (left anySatisfy: [ :each | (came includes: each) not ]) and: [ came anySatisfy: [ :each | (left includes: each) not ] ] ]);
		setObjects: nil held: nil users: #() methods: #();
		complete
]

{ #category : #constants }
VariableChanges class >> textOfCount: anInteger [
	"12,408."
	| digits |
	digits := anInteger printString.
	^ [ :builder |
		digits doWithIndex: [ :each :index |
			(index > 1 and: [ (digits size - index + 1) \\ 3 = 0 ]) ifTrue: [ builder nextPutAll: ',' ].
			builder nextPut: each ].
		builder contents ] value: StringBuilder new
]

{ #category : #constants }
VariableChanges class >> textOfNames: someNames [
	"`alpha`; `alpha` and `beta`; `alpha`, `beta` and `gamma`."
	^ self textOf: (someNames collect: [ :each | '`', each asString, '`' ]) asArray
]

{ #category : #constants }
VariableChanges class >> textOf: someStrings [
	"The strings as they follow each other in a sentence."
	^ [ :builder |
		someStrings doWithIndex: [ :each :index |
			index = 1 ifFalse: [ builder nextPutAll: (index = someStrings size ifTrue: [ ' and ' ] ifFalse: [ ', ' ]) ].
			builder nextPutAll: each ].
		builder contents ] value: StringBuilder new
]

{ #category : #constants }
VariableChanges class >> textOfMethods: someMethods [
	"The names of someMethods, the first five of many: Account>>fee, Savings class>>rate and 7 more."
	| names |
	names := (someMethods collect: [ :each | self textOfMethod: each ]) asArray.
	^ self textOf: (names size > 6 ifTrue: [ (names copyFrom: 1 to: 5) , { (self textOfCount: names size - 5) , ' more' } ] ifFalse: [ names ])
]

{ #category : #constants }
VariableChanges class >> textOfMethod: anArray [
	"The name of a method { className. side. selector }."
	^ (anArray at: 1) asString , ((anArray at: 2) == #class ifTrue: [ ' class>>' ] ifFalse: [ '>>' ]) , (anArray at: 3) asString
]

{ #category : #'instance creation' }
VariableChanges >> objects: someCountsOrNil held: someIntegersOrNil users: someUsers methods: someMethods [
	"The same change with what was counted and the methods that it concerns."
	^ self class basicNew
		setClass: className added: added removed: removed renamed: renamed moved: isMoved open: isOpen;
		setObjects: someCountsOrNil held: someIntegersOrNil users: someUsers methods: someMethods;
		complete
]

{ #category : #initialization }
VariableChanges >> setClass: aName added: someNames removed: otherNames renamed: pairs moved: aBoolean open: anotherBoolean [
	className := aName.
	added := someNames asArray asReadOnlyCopy.
	removed := otherNames asArray asReadOnlyCopy.
	renamed := pairs asArray asReadOnlyCopy.
	isMoved := aBoolean.
	isOpen := anotherBoolean
]

{ #category : #initialization }
VariableChanges >> setObjects: someCountsOrNil held: someIntegersOrNil users: someUsers methods: someMethods [
	objects := someCountsOrNil ifNotNil: [ :counts | (counts collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy ].
	held := someIntegersOrNil ifNotNil: [ :counts | counts asArray asReadOnlyCopy ].
	users := (someUsers collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy.
	methods := (someMethods collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #accessing }
VariableChanges >> className [
	^ className
]

{ #category : #accessing }
VariableChanges >> added [
	^ added
]

{ #category : #accessing }
VariableChanges >> removed [
	^ removed
]

{ #category : #accessing }
VariableChanges >> renamed [
	^ renamed
]

{ #category : #accessing }
VariableChanges >> objects [
	^ objects
]

{ #category : #accessing }
VariableChanges >> held [
	^ held
]

{ #category : #accessing }
VariableChanges >> users [
	^ users
]

{ #category : #accessing }
VariableChanges >> methods [
	^ methods
]

{ #category : #testing }
VariableChanges >> isMoved [
	^ isMoved
]

{ #category : #testing }
VariableChanges >> isOpen [
	^ isOpen
]

{ #category : #accessing }
VariableChanges >> count [
	"How many objects there are of the class and of those below it, or nil."
	^ objects ifNotNil: [ :counts | counts inject: 0 into: [ :sum :each | sum + (each at: 2) ] ]
]

{ #category : #accessing }
VariableChanges >> lossesBeyond: somePairs [
	"{ name. count } for each variable that goes in which more objects have a value than somePairs, { name. count }
	too, says: what somebody has to be told. count is nil where nobody counted."
	| losses |
	losses := OrderedCollection new.
	removed doWithIndex: [ :each :index |
		| count said |
		count := held ifNotNil: [ :counts | counts at: index ].
		said := (somePairs detect: [ :pair | (pair at: 1) == each ] ifNone: [ { each. 0 } ]) at: 2.
		(count isNil or: [ count > said ]) ifTrue: [ losses add: { each. count } ] ].
	^ losses asArray
]

{ #category : #accessing }
VariableChanges >> users: someUsers [
	"The same change where only someUsers have to come along corrected."
	^ self objects: objects held: held users: someUsers methods: methods
]

{ #category : #text }
VariableChanges class >> textOfLosses: somePairs [
	"Who has a value in what goes, as a sentence's beginning: '412 objects have a value in `limit` and 1 object has
	a value in `note`'."
	^ self textOf: (somePairs collect: [ :pair |
		| count |
		count := pair at: 2.
		(count isNil ifTrue: [ 'objects may have' ] ifFalse: [ (self textOfCount: count) , (count = 1 ifTrue: [ ' object has' ] ifFalse: [ ' objects have' ]) ])
			, ' a value in `' , (pair at: 1) asString , '`' ]) asArray
]

{ #category : #text }
VariableChanges >> report [
	"What has happened, as the end of a sentence about the class: '412 objects have the new variable
	`rate` (400 of Account, 12 of Savings)'. Names stand in backticks."
	| var kinds count text |
	kinds := { added. removed. renamed } count: [ :each | each notEmpty ].
	isMoved ifTrue: [ kinds := kinds + 1 ].
	count := self count ifNil: [ 0 ].
	text := count = 0
		ifTrue: [ self textWithoutCount , '; no object of it exists yet' ]
		ifFalse: [ kinds = 1
			ifTrue: [ self textWithCount: count ]
			ifFalse: [ (self textOfObjects: count) , ' changed' , self textOfClasses , ': ' , self textWithoutCount ] ].
	^ methods isEmpty ifTrue: [ text ] ifFalse: [
		text , '. ' , (self class textOfMethods: methods) , (methods size = 1 ifTrue: [ ' uses' ] ifFalse: [ ' use' ]) , ' the new name now' ]
]

{ #category : #text }
VariableChanges >> plan [
	"What would happen, as the same: '`limit` goes, and the values that 412 objects have in it are gone'."
	| texts |
	texts := OrderedCollection new.
	added isEmpty ifFalse: [ texts add: (self class textOfNames: added) , (added size = 1 ifTrue: [ ' comes and holds nil' ] ifFalse: [ ' come and hold nil' ]) ].
	removed doWithIndex: [ :each :index |
		| count |
		count := held ifNotNil: [ :counts | counts at: index ].
		texts add: '`' , each asString , '` goes' , (count isNil
			ifTrue: [ ' with what it holds' ]
			ifFalse: [ count = 0
				ifTrue: [ ', and no object has a value in it' ]
				ifFalse: [ ', and the ' , (count = 1 ifTrue: [ 'value that 1 object has in it is gone' ] ifFalse: [ 'values that ' , (self textOfObjects: count) , ' have in it are gone' ]) ] ]) ].
	renamed do: [ :pair | texts add: '`' , (pair at: 1) asString , '` is called `' , (pair at: 2) asString , '`, and its values stay' ].
	isMoved ifTrue: [ texts add: 'the order of the variables changes, every value stays' ].
	^ self textOfParts: texts
]

{ #category : #text }
VariableChanges >> textOfObjects: anInteger [
	^ (self class textOfCount: anInteger) , (anInteger = 1 ifTrue: [ ' object' ] ifFalse: [ ' objects' ])
]

{ #category : #text }
VariableChanges >> textOfClasses [
	"Which class the objects are of, where a class below the changed one has any: ' (400 of Account, 12 of Savings)'."
	(objects allSatisfy: [ :each | (each at: 1) == className ]) ifTrue: [ ^ '' ].
	^ ' (' , ((objects collect: [ :each | (self class textOfCount: (each at: 2)) , ' of ' , (each at: 1) asString ]) inject: '' into: [ :text :each | text isEmpty ifTrue: [ each ] ifFalse: [ text , ', ' , each ] ]) , ')'
]

{ #category : #text }
VariableChanges >> textWithCount: anInteger [
	"The one thing that has happened, to so many objects."
	| objectsText |
	objectsText := self textOfObjects: anInteger.
	added isEmpty ifFalse: [
		^ objectsText , (anInteger = 1 ifTrue: [ ' has' ] ifFalse: [ ' have' ]) , ' the new variable' , (added size = 1 ifTrue: [ ' ' ] ifFalse: [ 's ' ]) , (self class textOfNames: added) , self textOfClasses ].
	removed isEmpty ifFalse: [
		^ objectsText , ' no longer' , (anInteger = 1 ifTrue: [ ' has ' ] ifFalse: [ ' have ' ]) , (self class textOfNames: removed) , self textOfClasses ].
	renamed isEmpty ifFalse: [
		^ self textOfRenamed , ' in ' , objectsText , self textOfClasses , ', and ' , (renamed size = 1 ifTrue: [ 'its' ] ifFalse: [ 'their' ]) , ' values stay' ].
	^ 'the order of the variables has changed, every value stays; ' , objectsText , (anInteger = 1 ifTrue: [ ' has it' ] ifFalse: [ ' have it' ]) , self textOfClasses
]

{ #category : #text }
VariableChanges >> textWithoutCount [
	| texts |
	texts := OrderedCollection new.
	added isEmpty ifFalse: [ texts add: (self class textOfNames: added) , (added size = 1 ifTrue: [ ' is new' ] ifFalse: [ ' are new' ]) ].
	removed isEmpty ifFalse: [ texts add: (self class textOfNames: removed) , (removed size = 1 ifTrue: [ ' is gone' ] ifFalse: [ ' are gone' ]) ].
	renamed isEmpty ifFalse: [ texts add: self textOfRenamed , ', and ' , (renamed size = 1 ifTrue: [ 'its' ] ifFalse: [ 'their' ]) , ' values stay' ].
	isMoved ifTrue: [ texts add: 'the order of the variables has changed, every value stays' ].
	^ self textOfParts: texts
]

{ #category : #text }
VariableChanges >> textOfRenamed [
	^ self class textOf: (renamed withIndexCollect: [ :pair :index |
		'`' , (pair at: 1) asString , (index = 1 ifTrue: [ '` is called `' ] ifFalse: [ '` `' ]) , (pair at: 2) asString , '`' , (index = 1 ifTrue: [ ' now' ] ifFalse: [ '' ]) ])
]

{ #category : #text }
VariableChanges >> textOfParts: someStrings [
	^ someStrings inject: '' into: [ :text :each | text isEmpty ifTrue: [ each ] ifFalse: [ text , '; ' , each ] ]
]

{ #category : #printing }
VariableChanges >> printOn: aStream [
	aStream nextPutAll: 'VariableChanges('; nextPutAll: (isOpen ifTrue: [ 'open' ] ifFalse: [ self plan ]); nextPut: $)
]
