"I add the organisation protocol shared by Class and Metaclass: the package, the category and
the class comment of the sources, kept in the image as protected metadata and answered by
immutable-read primitives."
Class {
	#name : #ClassDescription,
	#superclass : #Behavior,
	#category : 'Kernel-Objects'
}

{ #category : #accessing }
ClassDescription >> category [
	"The package category from the class header, as a String."
	<primitive: #behaviorCategory>
	self primitiveFailed
]

{ #category : #accessing }
ClassDescription >> package [
	"The name of the package the class was loaded from (its source directory), as a Symbol;
	nil for a class declared at run time (ValueClass named:fields:equalityKey:constraints:),
	which belongs to no package."
	<primitive: #behaviorPackage>
	self primitiveFailed
]

{ #category : #accessing }
ClassDescription >> comment [
	"The class comment from the sources, as a String, or an empty String."
	<primitive: #behaviorComment>
	self primitiveFailed
]

{ #category : #accessing }
ClassDescription >> instanceSide [
	self subclassResponsibility
]

{ #category : #accessing }
ClassDescription >> classSide [
	^ self instanceSide class
]

{ #category : #accessing }
ClassDescription >> theNonMetaClass [
	"Pharo's name for instanceSide."
	^ self instanceSide
]
