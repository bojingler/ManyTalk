"I am a set of IDs - session IDs, at first - kept as runs (TM6's slice 6a; TESSERA v1.6 §1.5, 'Monotonic IDs, retired ranges, and horizons': coverage, the closures a range makes and the retired ranges join what touches, and a range may hold 100,000 sessions a home never saw). My runs are sorted, disjoint and never touching, each { low. high } with low <= high, read-only; I am immutable, and two of me with the same runs are =. union:, difference: and intersection: answer new sets, walking the sorted runs once; includes: is a binary search; size counts the IDs. My canonical form (tce) is [[low, high], ...] in order, as the home's records and checkpoint carry it. I live in Tessera-Encoding, beside the other values every package shares, since the identity authority keeps the sessions closed at the authority as runs too (TM6's slice 6b)."
Class {
	#name : #TesseraIdRuns,
	#superclass : #IdentityObject,
	#instVars : [ 'runs' ],
	#category : 'Tessera-Encoding'
}

{ #category : #'instance creation' }
TesseraIdRuns class >> empty [
	"No ID."
	^ self new setRuns: #()
]

{ #category : #'instance creation' }
TesseraIdRuns class >> from: low to: high [
	"The IDs low to high, none where low > high."
	low > high ifTrue: [ ^ self empty ].
	^ self new setRuns: { { low. high } asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #'instance creation' }
TesseraIdRuns class >> fromRuns: someRuns [
	"The IDs of someRuns, each { low. high } (in any order, overlapping or touching; a run with low > high is empty): sorted, and what overlaps or touches merged. Also the decoder of my canonical form (tce)."
	| sorted merged |
	sorted := (someRuns reject: [ :each | each first > each last ]) asArray sorted: [ :a :b | a first <= b first ].
	merged := OrderedCollection new.
	sorted do: [ :each |
		(merged notEmpty and: [ each first <= (merged last last + 1) ])
			ifTrue: [ merged at: merged size put: { merged last first. merged last last max: each last } asReadOnlyCopy ]
			ifFalse: [ merged add: { each first. each last } asReadOnlyCopy ] ].
	^ self new setRuns: merged asArray asReadOnlyCopy
]

{ #category : #comparing }
TesseraIdRuns >> = anObject [
	^ anObject class == self class and: [ runs = anObject runs ]
]

{ #category : #combining }
TesseraIdRuns >> difference: aRuns [
	"My IDs that aRuns does not hold, walking the two sorted lists once."
	| other result var j |
	other := aRuns runs.
	result := OrderedCollection new.
	j := 1.
	runs do: [ :run | | var low |
		low := run first.
		[ j <= other size and: [ (other at: j) last < low ] ] whileTrue: [ j := j + 1 ].
		[ j <= other size and: [ low <= run last and: [ (other at: j) first <= run last ] ] ] whileTrue: [ | cut |
			cut := other at: j.
			cut first > low ifTrue: [ result add: { low. cut first - 1 } asReadOnlyCopy ].
			cut last <= run last
				ifTrue: [ low := cut last + 1. j := j + 1 ]
				ifFalse: [ low := run last + 1 ] ].
		low <= run last ifTrue: [ result add: { low. run last } asReadOnlyCopy ] ].
	^ self class new setRuns: result asArray asReadOnlyCopy
]

{ #category : #enumerating }
TesseraIdRuns >> do: aBlock [
	"Evaluate aBlock with each run, { low. high }, in order."
	runs do: aBlock
]

{ #category : #accessing }
TesseraIdRuns >> first [
	"My lowest ID; nil when I am empty."
	^ runs isEmpty ifTrue: [ nil ] ifFalse: [ runs first first ]
]

{ #category : #comparing }
TesseraIdRuns >> hash [
	^ runs hash
]

{ #category : #testing }
TesseraIdRuns >> includes: anInteger [
	"Whether anInteger is one of my IDs."
	^ (self runHolding: anInteger) notNil
]

{ #category : #accessing }
TesseraIdRuns >> runHolding: anInteger [
	"My run that holds anInteger, { low. high }, or nil where none does: a binary search."
	| var low var high |
	low := 1.
	high := runs size.
	[ low <= high ] whileTrue: [ | mid run |
		mid := (low + high) // 2.
		run := runs at: mid.
		anInteger < run first
			ifTrue: [ high := mid - 1 ]
			ifFalse: [ anInteger > run last ifTrue: [ low := mid + 1 ] ifFalse: [ ^ run ] ] ].
	^ nil
]

{ #category : #testing }
TesseraIdRuns >> includesAll: aRuns [
	"Whether every ID of aRuns is one of mine."
	^ (aRuns difference: self) isEmpty
]

{ #category : #combining }
TesseraIdRuns >> intersection: aRuns [
	"The IDs of both, walking the two sorted lists once."
	| other result var i var j |
	other := aRuns runs.
	result := OrderedCollection new.
	i := 1.
	j := 1.
	[ i <= runs size and: [ j <= other size ] ] whileTrue: [ | a b low high |
		a := runs at: i.
		b := other at: j.
		low := a first max: b first.
		high := a last min: b last.
		low <= high ifTrue: [ result add: { low. high } asReadOnlyCopy ].
		a last < b last ifTrue: [ i := i + 1 ] ifFalse: [ j := j + 1 ] ].
	^ self class new setRuns: result asArray asReadOnlyCopy
]

{ #category : #testing }
TesseraIdRuns >> isEmpty [
	^ runs isEmpty
]

{ #category : #testing }
TesseraIdRuns >> notEmpty [
	^ runs notEmpty
]

{ #category : #printing }
TesseraIdRuns >> printOn: aStream [
	aStream nextPutAll: 'TesseraIdRuns'.
	runs do: [ :each | aStream space; print: each first; nextPut: $-; print: each last ]
]

{ #category : #accessing }
TesseraIdRuns >> runs [
	"My runs, { low. high } each, sorted, disjoint, never touching; read-only."
	^ runs
]

{ #category : #initialization }
TesseraIdRuns >> setRuns: anArray [
	runs := anArray
]

{ #category : #accessing }
TesseraIdRuns >> size [
	"How many IDs I hold."
	^ runs inject: 0 into: [ :sum :each | sum + (each last - each first + 1) ]
]

{ #category : #encoding }
TesseraIdRuns >> tce [
	"[[low, high], ...] in order: the canonical form the home's records and checkpoint carry (fromRuns: reads it back)."
	^ runs
]

{ #category : #combining }
TesseraIdRuns >> union: aRuns [
	"The IDs of either: what overlaps or touches merged."
	^ self class fromRuns: runs , aRuns runs
]
