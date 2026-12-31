Extension { #name : #Symbol }

{ #category : #'*Strongtalk-DeltaBlue' }
Symbol >> customHash [
	"My place in a SomDictionary, the same on every system."
	^ self size
]
