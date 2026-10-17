"I add the organisation protocol shared by Class and Metaclass: the category and the class
comment of the sources, kept in the image as protected metadata."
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
