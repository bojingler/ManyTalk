"I am a deployment's static directory in Phase 0 (TESSERA §1.1.2, 'Creating a home'; Appendix A, Homes: a static directory, fixed placement; TM5's slice 5a3): a plain object that records each home's replica group and its placement generation, 1 from the record on. A home is created in three steps — the identity authority issues its homeId (TesseraAuthority createHome), I record its group (record:group:), and the group commits its creation —, so that I name a home's group before its creation commits. A record is never changed: a home recorded already is refused, and so is a home past the profile's bound (TesseraProfile homesBound, 64), with TesseraDirectoryRefused, nothing recorded. Readers: groupOf:, generationOf: (nil for a home I do not record), homes in the order recorded, homesOf: a group, entries ({ home. group. generation } each, read-only, to cross to a caller). A simulated world keeps one (TesseraWorld directory); a move, which would raise a generation, is not in Phase 0."
Class {
	#name : #TesseraDirectory,
	#superclass : #IdentityObject,
	#instVars : [ 'entries', 'order' ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraDirectory class >> new [
	^ super new setUp
]

{ #category : #reading }
TesseraDirectory >> entries [
	"{ home. group. generation } of every home I record, in the order recorded, read-only."
	^ ((order collect: [ :each | ({ each } , (entries at: each)) asReadOnlyCopy ]) asArray) asReadOnlyCopy
]

{ #category : #reading }
TesseraDirectory >> generationOf: aHome [
	"aHome's placement generation, or nil when I do not record it."
	^ (entries at: aHome ifAbsent: [ ^ nil ]) last
]

{ #category : #reading }
TesseraDirectory >> groupOf: aHome [
	"The group recorded for aHome, or nil."
	^ (entries at: aHome ifAbsent: [ ^ nil ]) first
]

{ #category : #reading }
TesseraDirectory >> homes [
	"The homes I record, in the order recorded."
	^ order asArray asReadOnlyCopy
]

{ #category : #reading }
TesseraDirectory >> homesOf: aGroup [
	"The homes recorded in aGroup, in the order recorded."
	^ (order select: [ :each | (self groupOf: each) = aGroup ]) asArray asReadOnlyCopy
]

{ #category : #recording }
TesseraDirectory >> record: aHome group: aGroup [
	"Record aHome in group aGroup at placement generation 1 (§1.1.2's second step), before the group commits its creation; refused for a home I record already, whose placement is fixed, and past the profile's bound on homes. Answers the generation."
	(entries includesKey: aHome) ifTrue: [ ^ TesseraDirectoryRefused new signal: 'home ' , aHome printString , ' is recorded already' ].
	order size >= TesseraProfile homesBound ifTrue: [ ^ TesseraDirectoryRefused new signal: 'at most ' , TesseraProfile homesBound printString , ' homes (Appendix A)' ].
	entries at: aHome put: { aGroup. 1 } asReadOnlyCopy.
	order add: aHome.
	^ 1
]

{ #category : #initialization }
TesseraDirectory >> setUp [
	entries := Dictionary new.
	order := OrderedCollection new
]
