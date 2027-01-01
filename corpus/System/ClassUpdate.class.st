"I describe a header change of an existing class for PackageManager (ADR-021 C.4): the class by name,
the new Tonel header text, the new comment (nil: the header's leading comment, else unchanged) and
the methods that come with the change. The manager classifies the header first (Classification):
- one that changes nothing answers #noChange and publishes nothing;
- an ordinary one — the comment, the category, the package, an added class variable — is applied in
  place through Class >> privateUpdate:;
- one that changes the instance variables of an ordinary class is applied in place too, to the class
  and to every object of it that exists (§28.3, Layout modification of identity classes; D274),
  together with what it changes besides and with my methods, in one event. Each object keeps what it
  has in each variable that stays, wherever it stands. A variable that goes while another one comes may
  be the same under another name: renamed says so, { #amount -> #balance }, or that none is, #(). Until
  it says something, the change is refused. The methods that use a variable which goes come along; those
  whose variable gets another name have it in their sources afterwards, by themselves. And a method of a
  class below the changed one comes along too, with its class's name as a fourth element. What the
  objects have in a variable that goes, goes with it. Where somebody was asked, removed says what they
  were told: { #limit -> 412 } for at most 412 objects with a value in it, #() where nobody has one. Are there
  more by the time of the change, it is refused. nil, which a program's change has, asks for no number;
- any other is refused with its Classification, and nothing changes.
Each change applied is published as #classChanged, and my methods as #methodAdded or #methodChanged.
Only a change of the instance variables takes methods: any other saves them one by one (MethodSave).
I am a value of Symbols, Strings and read-only Arrays of them, which crosses every boundary as data."
Class {
	#name : #ClassUpdate,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #className, #definition, #comment, #methods, #renamed, #removed ],
	#category : 'System'
}

{ #category : #'instance creation' }
ClassUpdate class >> className: aName definition: aHeaderString comment: aStringOrNil [
	"The header change of the class aName names to aHeaderString, with aStringOrNil as its comment."
	^ self className: aName definition: aHeaderString comment: aStringOrNil methods: #()
]

{ #category : #'instance creation' }
ClassUpdate class >> className: aName definition: aHeaderString comment: aStringOrNil methods: aCollectionOfTriples [
	"The same with the methods aCollectionOfTriples gives as { side. source. category } Arrays, one of a class
	below with its name as a fourth element: each
	is compiled for the class as the header leaves it, and replaces the one of its selector. Nothing is
	said of a variable that gets another name."
	^ self className: aName definition: aHeaderString comment: aStringOrNil methods: aCollectionOfTriples renamed: nil
]

{ #category : #'instance creation' }
ClassUpdate class >> className: aName definition: aHeaderString comment: aStringOrNil methods: aCollectionOfTriples renamed: aCollectionOrNil [
	"The same with the instance variables that only get another name, each old -> new or { old. new }:
	what the objects have in them stays. #() says that none does, nil that nobody has said it."
	^ self className: aName definition: aHeaderString comment: aStringOrNil methods: aCollectionOfTriples renamed: aCollectionOrNil removed: nil
]

{ #category : #'instance creation' }
ClassUpdate class >> className: aName definition: aHeaderString comment: aStringOrNil methods: aCollectionOfTriples renamed: aCollectionOrNil removed: anotherCollectionOrNil [
	"The same with what somebody was told of the variables that go, each name -> count or { name. count }: at
	most so many objects have a value in it. One that isn't named may have none. nil compares nothing."
	(aName isSymbol or: [ aName isString ]) ifFalse: [ ^ InvalidArgument signal: 'a class is named by a Symbol' ].
	aHeaderString isString ifFalse: [ ^ InvalidArgument signal: 'a class definition is its Tonel header text, a String' ].
	^ self basicNew
		setClassName: aName asSymbol
		definition: aHeaderString
		comment: aStringOrNil
		methods: (self methodTriples: aCollectionOfTriples)
		renamed: (self renamedPairs: aCollectionOrNil)
		removed: (self removedPairs: anotherCollectionOrNil);
		complete
]

{ #category : #'instance creation' }
ClassUpdate class >> removedPairs: aCollectionOrNil [
	"aCollectionOrNil as a read-only Array of { name. count }, a Symbol and an Integer, or nil."
	aCollectionOrNil isNil ifTrue: [ ^ nil ].
	^ (aCollectionOrNil asArray collect: [ :each |
		| pair |
		pair := (each isKindOf: Association) ifTrue: [ { each key. each value } ] ifFalse: [ each ].
		(pair isArray and: [ pair size = 2 and: [ ((pair at: 1) isSymbol or: [ (pair at: 1) isString ]) and: [ (pair at: 2) isInteger and: [ (pair at: 2) >= 0 ] ] ] ])
			ifFalse: [ ^ InvalidArgument signal: 'a variable that goes is given as name -> the number of objects that have a value in it' ].
		{ (pair at: 1) asSymbol. pair at: 2 } asReadOnlyCopy ]) asReadOnlyCopy
]

{ #category : #'instance creation' }
ClassUpdate class >> renamedPairs: aCollectionOrNil [
	"aCollectionOrNil as a read-only Array of { old. new }, both Symbols, or nil."
	aCollectionOrNil isNil ifTrue: [ ^ nil ].
	^ (aCollectionOrNil asArray collect: [ :each |
		| pair |
		pair := (each isKindOf: Association) ifTrue: [ { each key. each value } ] ifFalse: [ each ].
		(pair isArray and: [ pair size = 2 and: [ pair allSatisfy: [ :name | name isSymbol or: [ name isString ] ] ] ])
			ifFalse: [ ^ InvalidArgument signal: 'a variable that gets another name is given as old -> new' ].
		{ (pair at: 1) asSymbol. (pair at: 2) asSymbol } asReadOnlyCopy ]) asReadOnlyCopy
]

{ #category : #initialization }
ClassUpdate >> setClassName: aName definition: aHeaderString comment: aStringOrNil methods: anArray renamed: anArrayOrNil removed: anotherArrayOrNil [
	className := aName.
	definition := aHeaderString.
	comment := aStringOrNil.
	methods := anArray.
	renamed := anArrayOrNil.
	removed := anotherArrayOrNil
]

{ #category : #accessing }
ClassUpdate >> kind [
	^ #classUpdate
]

{ #category : #accessing }
ClassUpdate >> className [
	"The name of the class whose header changes."
	^ className
]

{ #category : #accessing }
ClassUpdate >> definition [
	"The new Tonel header text."
	^ definition
]

{ #category : #accessing }
ClassUpdate >> comment [
	"The new class comment, or nil."
	^ comment
]

{ #category : #accessing }
ClassUpdate >> methods [
	"The methods that come with the change: a read-only Array of { side. source. category }."
	^ methods
]

{ #category : #accessing }
ClassUpdate >> renamed [
	"The instance variables that only get another name, a read-only Array of { old. new }, or nil where
	nobody has said whether any does."
	^ renamed
]

{ #category : #accessing }
ClassUpdate >> removed [
	"The instance variables that go and how many objects somebody was told to have a value in each, a read-only
	Array of { name. count }, or nil where nobody was asked."
	^ removed
]

{ #category : #applying }
ClassUpdate >> applyIn: aPackageManager [
	^ aPackageManager applyClassUpdate: self
]
