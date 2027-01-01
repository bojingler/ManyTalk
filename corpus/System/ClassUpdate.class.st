"I describe a header change of an existing class for PackageManager (ADR-021 C.4): the class by name,
the new Tonel header text, the new comment (nil: the header's leading comment, else unchanged) and
the methods that come with the change. The manager classifies the header first (Classification):
- one that changes nothing answers #noChange and publishes nothing;
- an ordinary one — the comment, the category, the package, an added class variable — is applied in
  place through Class >> privateUpdate:;
- one that adds instance variables behind those the class has is applied in place too, to the class
  and to every object of it that exists (§28.3, Layout modification of identity classes; D274),
  together with what it changes besides and with my methods, in one event;
- any other is refused with its Classification, and nothing changes.
Each change applied is published as #classChanged, and my methods as #methodAdded or #methodChanged.
Only a change of the instance variables takes methods: any other saves them one by one (MethodSave).
I am a value of Symbols, Strings and read-only Arrays of them, which crosses every boundary as data."
Class {
	#name : #ClassUpdate,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #className, #definition, #comment, #methods ],
	#category : 'System'
}

{ #category : #'instance creation' }
ClassUpdate class >> className: aName definition: aHeaderString comment: aStringOrNil [
	"The header change of the class aName names to aHeaderString, with aStringOrNil as its comment."
	^ self className: aName definition: aHeaderString comment: aStringOrNil methods: #()
]

{ #category : #'instance creation' }
ClassUpdate class >> className: aName definition: aHeaderString comment: aStringOrNil methods: aCollectionOfTriples [
	"The same with the methods aCollectionOfTriples gives as { side. source. category } Arrays: each
	is compiled for the class as the header leaves it, and replaces the one of its selector."
	(aName isSymbol or: [ aName isString ]) ifFalse: [ ^ InvalidArgument signal: 'a class is named by a Symbol' ].
	aHeaderString isString ifFalse: [ ^ InvalidArgument signal: 'a class definition is its Tonel header text, a String' ].
	^ self basicNew
		setClassName: aName asSymbol
		definition: aHeaderString
		comment: aStringOrNil
		methods: (self methodTriples: aCollectionOfTriples);
		complete
]

{ #category : #initialization }
ClassUpdate >> setClassName: aName definition: aHeaderString comment: aStringOrNil methods: anArray [
	className := aName.
	definition := aHeaderString.
	comment := aStringOrNil.
	methods := anArray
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

{ #category : #applying }
ClassUpdate >> applyIn: aPackageManager [
	^ aPackageManager applyClassUpdate: self
]
