"Fixture of DeepCopyTest (slice WS-K75): a Bag that counts its elements by identity, in an
IdentityDictionary, so that two equal but distinct elements are two elements. Bag >> deepCopyInto:
keeps the counts in a dictionary of the same class (species), so its deep copy still counts them
apart."
Class {
	#name : #DeepCopyIdentityBag,
	#superclass : #Bag,
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
DeepCopyIdentityBag class >> new: capacity [
	"An empty Bag counting by identity."
	^ self basicNew setCounts: (IdentityDictionary new: capacity)
]

{ #category : #accessing }
DeepCopyIdentityBag >> distinctElements [
	"How many distinct elements I count."
	^ counts size
]
