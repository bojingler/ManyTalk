"I describe the removal of a package from PackageManager's registry (ADR-021 C.6, the browser's
code.removePackage): the package's name. In the manager's turn a package with classes in the
image (ClassDescription >> package) is refused — remove its classes first (ClassRemoval, slice
WS-C8.2) —, a name the registry does not know answers notFound, and otherwise the record leaves
the registry and #packageRemoved is published. Nothing of this touches the corpus's files. I am a
value of one Symbol, reference-free (ADR-016 §2)."
Class {
	#name : #PackageRemoval,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #name ],
	#category : 'System'
}

{ #category : #'instance creation' }
PackageRemoval class >> name: aName [
	"The removal of the package aName (a Symbol or a String) names."
	(aName isSymbol or: [ aName isString ]) ifFalse: [ ^ InvalidArgument signal: 'a package is named by a Symbol' ].
	^ self basicNew setName: aName asSymbol; complete
]

{ #category : #initialization }
PackageRemoval >> setName: aName [
	name := aName
]

{ #category : #accessing }
PackageRemoval >> kind [
	^ #packageRemoval
]

{ #category : #accessing }
PackageRemoval >> name [
	"The name of the package to remove."
	^ name
]

{ #category : #applying }
PackageRemoval >> applyIn: aPackageManager [
	^ aPackageManager applyPackageRemoval: self
]

{ #category : #printing }
PackageRemoval >> printOn: aStream [
	aStream nextPutAll: 'PackageRemoval('; print: name; nextPut: $)
]
