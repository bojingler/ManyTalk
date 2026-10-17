"I am the class of every instance-side class object. A class is a global, named behavior with a
metaclass as its class. Its name is bound in Smalltalk (the SystemDictionary) through the
synchronised binding-modification protocol (§1.10): rebinding a name does not alter existing
instances, descriptors or hashes."
Class {
	#name : #Class,
	#superclass : #ClassDescription,
	#category : 'Kernel-Objects'
}

{ #category : #accessing }
Class >> instanceSide [
	^ self
]

{ #category : #accessing }
Class >> classVariableNames [
	"The names of the class variables declared in the class header, as an Array of Strings."
	<primitive: #classVariableNames>
	self primitiveFailed
]

{ #category : #testing }
Class >> isMeta [
	^ false
]

{ #category : #initialization }
Class >> initialize [
	"Classes are initialised by the image builder; subclasses may override to set up class
	variables when the image is built."
	^ self
]
