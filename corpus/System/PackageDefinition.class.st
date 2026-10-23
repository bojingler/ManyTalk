"I describe the definition of a package at run time for PackageManager (ADR-021 C.6, the
browser's code.definePackage): its name (a Symbol), the names of the packages it requires (a
read-only Array of Symbols, every one a package the manager's registry knows) and its comment (a
String or nil). The policies of a package defined in the image are #immutable for its temporaries
(ADR-012) and for its class variables (ADR-014): code written in the image is ManyTalk's. In the
manager's turn the definition joins the registry and #packageDefined is published; a name the
registry already holds, or a requirement it does not, answers the refusal refused and changes
nothing. Until WS-B7.1 lowers the manifests' Package values to Smalltalk packages, the manager's
registry also records the packages the image was built from as instances of mine (their
requirements and comments unknown: an empty Array and nil); PackageManager packageNamed: answers
the record either way. I am a value of Symbols, Strings and a read-only Array of Symbols, which
crosses every boundary as data (the Array keeps me from the reference-free mark of ADR-016 §2)."
Class {
	#name : #PackageDefinition,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #name, #requires, #comment ],
	#category : 'System'
}

{ #category : #'instance creation' }
PackageDefinition class >> name: aName requires: aCollectionOfNames comment: aStringOrNil [
	"The definition of the package aName names, requiring the packages aCollectionOfNames names
	(Symbols or Strings), with aStringOrNil as its comment. InvalidArgument for a name that is
	not a Symbol or a String, or a requirement that is not one."
	| requirements |
	(aName isSymbol or: [ aName isString ]) ifFalse: [ ^ InvalidArgument signal: 'a package is named by a Symbol' ].
	aName isEmpty ifTrue: [ ^ InvalidArgument signal: 'a package name is not empty' ].
	requirements := aCollectionOfNames asArray collect: [ :each |
		(each isSymbol or: [ each isString ]) ifFalse: [ ^ InvalidArgument signal: 'a package requirement is named by a Symbol' ].
		each asSymbol ].
	^ self basicNew
		setName: aName asSymbol requires: requirements asReadOnlyCopy comment: aStringOrNil;
		complete
]

{ #category : #'instance creation' }
PackageDefinition class >> name: aName [
	"A package requiring nothing, without a comment."
	^ self name: aName requires: #() comment: nil
]

{ #category : #initialization }
PackageDefinition >> setName: aName requires: anArray comment: aStringOrNil [
	name := aName.
	requires := anArray.
	comment := aStringOrNil
]

{ #category : #accessing }
PackageDefinition >> kind [
	^ #packageDefinition
]

{ #category : #accessing }
PackageDefinition >> name [
	"The package's name, a Symbol."
	^ name
]

{ #category : #accessing }
PackageDefinition >> requires [
	"The names of the packages the package requires, a read-only Array of Symbols."
	^ requires
]

{ #category : #accessing }
PackageDefinition >> comment [
	"The package comment, a String or nil."
	^ comment
]

{ #category : #accessing }
PackageDefinition >> temporaries [
	"The temporaries policy of a package defined in the image (ADR-012 §6): #immutable."
	^ #immutable
]

{ #category : #accessing }
PackageDefinition >> classVariables [
	"The class-variables policy of a package defined in the image (ADR-014 §6): #immutable."
	^ #immutable
]

{ #category : #applying }
PackageDefinition >> applyIn: aPackageManager [
	^ aPackageManager applyPackageDefinition: self
]

{ #category : #printing }
PackageDefinition >> printOn: aStream [
	aStream nextPutAll: 'PackageDefinition('; print: name.
	requires isEmpty ifFalse: [ aStream nextPutAll: ' requires '; print: requires ].
	aStream nextPut: $)
]
