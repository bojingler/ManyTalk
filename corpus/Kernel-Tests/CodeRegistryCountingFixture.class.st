"Fixture of CodeRegistryTest's lookup test (slice WS-K46): a CodeRegistry, used as a plain object, that records every name packageOfCategory: asks it to know (knowsPackageNamed:), so that the test tells by counting, never by time, that an extension category's package is looked up by its candidates alone, however many names the registry knows."
Class {
	#name : #CodeRegistryCountingFixture,
	#superclass : #CodeRegistry,
	#instVars : [ 'asked' ],
	#category : 'Kernel-Tests'
}

{ #category : #counting }
CodeRegistryCountingFixture >> knowsPackageNamed: aString [
	"Record the name asked."
	self asked add: aString copy.
	^ super knowsPackageNamed: aString
]

{ #category : #accessing }
CodeRegistryCountingFixture >> asked [
	"The names asked, in order."
	asked == nil ifTrue: [ asked := OrderedCollection new ].
	^ asked
]

{ #category : #accessing }
CodeRegistryCountingFixture >> forget [
	"Start the record again."
	asked := nil
]
