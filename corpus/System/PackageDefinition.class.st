"I describe the definition of a package at run time for PackageManager (ADR-021 C.6, the
browser's code.definePackage): its name (a Symbol), the names of the packages it requires (a
read-only Array of Symbols, every one a package the manager's registry knows) and its comment (a
String or nil). The policies of a package defined in the image are #immutable for its temporaries
(ADR-012) and for its class variables (ADR-014): code written in the image is ManyTalk's. In the
manager's turn the definition joins the registry as a Package record (the value Smalltalk
packages holds for the packages the image was built from, WS-B7.1) and #packageDefined is
published; a name the registry already holds, or a requirement it does not, answers the refusal
refused and changes nothing. I am a value of Symbols, Strings and a read-only Array of Symbols,
which crosses every boundary as data (the Array keeps me from the reference-free mark of ADR-016
§2).

Since slice WS-K42 (ADR-035 K.4 item 3: define_package of an existing package) I also redefine a
package in place: redefining:requires:comment: makes a definition whose redefines is true, which
the manager's turn applies to a package its registry holds — notFound otherwise —, its record
replaced by one of the requirements and the comment given and the policies the record had (a
package of the image may be #classic), #packageChanged published. A requirement the registry does
not hold, or one through which the package would require itself (a cycle, the package itself
among them), is refused before effect. The requirements and the comment are given whole: a tool
that keeps one of them reads it from the record first."
Class {
	#name : #PackageDefinition,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #name, #requires, #comment, #redefines ],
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
		setName: aName asSymbol requires: requirements asReadOnlyCopy comment: aStringOrNil redefines: false;
		complete
]

{ #category : #'instance creation' }
PackageDefinition class >> redefining: aName requires: aCollectionOfNames comment: aStringOrNil [
	"The redefinition of the existing package aName names (slice WS-K42): its record's
	requirements become aCollectionOfNames and its comment aStringOrNil, its policies kept.
	InvalidArgument as for name:requires:comment:."
	| definition |
	definition := self name: aName requires: aCollectionOfNames comment: aStringOrNil.
	^ self basicNew
		setName: definition name requires: definition requires comment: definition comment redefines: true;
		complete
]

{ #category : #'instance creation' }
PackageDefinition class >> name: aName [
	"A package requiring nothing, without a comment."
	^ self name: aName requires: #() comment: nil
]

{ #category : #initialization }
PackageDefinition >> setName: aName requires: anArray comment: aStringOrNil redefines: aBoolean [
	name := aName.
	requires := anArray.
	comment := aStringOrNil.
	redefines := aBoolean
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
PackageDefinition >> redefines [
	"Whether I redefine a package the registry holds (redefining:requires:comment:) rather than
	define a new one."
	^ redefines == true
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
	aStream nextPutAll: (self redefines ifTrue: [ 'PackageDefinition(redefining ' ] ifFalse: [ 'PackageDefinition(' ]); print: name.
	requires isEmpty ifFalse: [ aStream nextPutAll: ' requires '; print: requires ].
	aStream nextPut: $)
]
