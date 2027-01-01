"I know how the instance variables of the classes were named whose objects a node's homes store, from one start to the next. A stored object holds the values of its variables in their order and no name (edition 18, R3): what was stored with the variables label and count is read by a class with count and label without a word, and each then holds what was the other's. A class with one variable more or less is refused by whoever reads the object (TesseraObjectCodec fillNamed:from:).

I keep each form that I saw of a class, in the file classes of the node's data directory: a record (TesseraFileStore recordOf:) of TCE-1's [1, [[the class's name, [[the names of its variables, those of its superclasses first], ...]], ...]], names as UTF-8 bytes. A class is refused that has as many variables as a form I saw and other names. A start with a wrong class, which ends as the first object is read, leaves its form here too, and bars nobody: the class as it was has a form of its own.

The file is this node's alone. It is no part of the group's log or of a checkpoint, where a node of an earlier version, beside which this one runs while a deployment is updated, would not know it. So I don't see two nodes that were given different classes at their first start, nor a class that was changed before the first start with me."
Class {
	#name : #TesseraStoredClasses,
	#superclass : #IdentityObject,
	#category : 'Tessera-Node'
}

{ #category : #checking }
TesseraStoredClasses class >> checkClassesOf: someConfigurations on: aDisk [
	"Check the classes of every home that one of someConfigurations (TesseraHomeConfiguration) names, as the image has them now."
	| names |
	names := Set new.
	someConfigurations do: [ :each |
		names add: each rootClass asSymbol.
		each classNames do: [ :name | names add: name asSymbol ] ].
	self check: ((names asArray sorted: [ :a :b | a asString <= b asString ]) collect: [ :each |
		{ each asString utf8Encoded. ((Behavior allInstanceVariableNamesOf: (Smalltalk at: each)) collect: [ :one | one asString utf8Encoded ]) asArray } ]) on: aDisk
]

{ #category : #checking }
TesseraStoredClasses class >> check: someForms on: aDisk [
	"Refuse a class of someForms, { its name. the names of its variables } each, that has as many variables as a form seen before and other names (TesseraEncodingError); else note the forms that are new. Nothing is written where there is none."
	| known var changed |
	known := self knownOn: aDisk.
	changed := false.
	someForms do: [ :each | | forms same |
		forms := known at: each first ifAbsent: [ #() ].
		same := (forms select: [ :one | one size = each last size ]) asArray.
		same isEmpty ifFalse: [ (same anySatisfy: [ :one | self is: one the: each last ]) ifFalse: [ ^ self refuse: each storedAs: same last ] ].
		same isEmpty ifTrue: [
			known at: each first put: (forms asArray copyWith: each last).
			changed := true ] ].
	changed ifTrue: [ aDisk replace: self path bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 1.
		((known keys asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ]) collect: [ :name | { name. known at: name } ]) asArray })) ]
]

{ #category : #private }
TesseraStoredClasses class >> is: someNames the: otherNames [
	1 to: someNames size do: [ :i | (someNames at: i) = (otherNames at: i) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #private }
TesseraStoredClasses class >> knownOn: aDisk [
	"The forms seen before, by the class's name; none where there is no file yet."
	| size var body known |
	known := Dictionary new.
	size := aDisk sizeOf: self path.
	size isNil ifTrue: [ ^ known ].
	body := TesseraFileStore bodyOfRecord: (aDisk read: self path from: 0 count: size).
	body isNil ifFalse: [ body := TesseraRecords decoded: body ].
	(body isArray and: [ body size = 2 and: [ body first = 1 ] ]) ifFalse: [
		^ TesseraEncodingError new signal: 'the file ' , self path , ' in the data directory is damaged. It tells how the variables of the stored classes were named. Remove it if no class of this deployment was changed: the next start writes it anew' ].
	body last do: [ :each | known at: each first put: each last ].
	^ known
]

{ #category : #accessing }
TesseraStoredClasses class >> path [
	"The file in a node's data directory."
	^ 'classes'
]

{ #category : #private }
TesseraStoredClasses class >> refuse: aForm storedAs: someNames [
	^ TesseraEncodingError new signal: 'the class ' , aForm first utf8Decoded , ' has the instance variables ' , (self textOf: aForm last) , ', and this node has stored its objects with ' , (self textOf: someNames)
		, ': each value would come into the wrong variable. Start the node with the class as it was. If it is right all the same, since a variable got another name and kept its meaning, or since no object of the class was ever stored, remove the file ' , self path , ' in the data directory of every node first'
]

{ #category : #private }
TesseraStoredClasses class >> textOf: someNames [
	| stream |
	stream := WriteStream on: String new.
	stream nextPutAll: '('.
	someNames withIndexDo: [ :each :i |
		i > 1 ifTrue: [ stream nextPutAll: ' ' ].
		stream nextPutAll: each utf8Decoded ].
	stream nextPutAll: ')'.
	^ stream contents
]
