"I am the class of class-side behaviors: every class C has exactly one metaclass whose sole
instance is C. Metaclasses are runtime-protected like classes; they are created by the image
builder and by the privileged class-creation primitive, never by ordinary new."
Class {
	#name : #Metaclass,
	#superclass : #ClassDescription,
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
Metaclass class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
Metaclass >> soleInstance [
	"The class whose class-side behavior I am."
	<primitive: #metaclassSoleInstance>
	self primitiveFailed
]

{ #category : #accessing }
Metaclass >> instanceSide [
	^ self soleInstance
]

{ #category : #accessing }
Metaclass >> classVarNames [
	"The class variables of my class, which its class side shares."
	^ self instanceSide classVarNames
]

{ #category : #accessing }
Metaclass >> name [
	^ self soleInstance name , ' class'
]

{ #category : #accessing }
Metaclass >> category [
	^ self soleInstance category
]

{ #category : #accessing }
Metaclass >> comment [
	^ self soleInstance comment
]

{ #category : #testing }
Metaclass >> isMeta [
	^ true
]
