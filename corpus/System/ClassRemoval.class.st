"I describe the removal of a class for PackageManager (ADR-021 C.6, the browser's
code.removeClass): the class by name. The manager refuses a class with subclasses bound to their
names (the refusal names them) and every class of the kernel's, System's and SUnit's packages —
the image's services are their classes —; otherwise it unbinds the name through Smalltalk
removeKey: (WS-A11.1's primitive globalRemove: the table's entry goes, the binding object keeps its
value for the compiled code that holds it, §28.6.6), which publishes #classRemoved, and leaves the
class object to reachability, retired. Declared by slice WS-C8.1 so the value hierarchy of
CodeChange is complete; applied since slice WS-C8.2. I am a value of one Symbol, reference-free
(ADR-016 §2)."
Class {
	#name : #ClassRemoval,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #className ],
	#category : 'System'
}

{ #category : #'instance creation' }
ClassRemoval class >> className: aName [
	"The removal of the class aName (a Symbol or a String) names."
	(aName isSymbol or: [ aName isString ]) ifFalse: [ ^ InvalidArgument signal: 'a class is named by a Symbol' ].
	^ self basicNew setClassName: aName asSymbol; complete
]

{ #category : #initialization }
ClassRemoval >> setClassName: aName [
	className := aName
]

{ #category : #accessing }
ClassRemoval >> kind [
	^ #classRemoval
]

{ #category : #accessing }
ClassRemoval >> className [
	"The name of the class to remove."
	^ className
]

{ #category : #applying }
ClassRemoval >> applyIn: aPackageManager [
	^ aPackageManager applyClassRemoval: self
]
