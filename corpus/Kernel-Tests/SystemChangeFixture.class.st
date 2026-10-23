"Fixture of SystemChangeNotifierTest (ADR-017 J): a class whose method dictionaries the test changes — it installs original and classOriginal under other selectors and removes them again — so the changes the notifier publishes name a class nothing else touches."
Class {
	#name : #SystemChangeFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
SystemChangeFixture class >> classOriginal [
	^ #classOriginal
]

{ #category : #fixture }
SystemChangeFixture >> original [
	^ #original
]

{ #category : #fixture }
SystemChangeFixture >> alternative [
	^ #alternative
]
