"I am a deployment's static directory in Phase 0 (TESSERA §1.1.2, 'Creating a home'; Appendix A, Homes: a static directory, fixed placement; TM5's slice 5a3): a plain object that records each home's replica group and its placement generation, which is my recovery lineage's number (inLineage:), 1 in the first. A home is created in three steps — the identity authority issues its homeId and its first reservations (TesseraAuthority createHome, reserveOidsFor:incarnation:), I record its group (record:group:) with the record of its first reservation of OIDs (record:group:serials:), and the group commits its creation —, so that I name a home's group before its creation commits. A record is never changed: a home recorded already is refused, and so is a home past the profile's bound (TesseraProfile homesBound, 64), with TesseraDirectoryRefused, nothing recorded. Readers: groupOf:, generationOf: (nil for a home I do not record), homes in the order recorded, homesOf: a group, entries ({ home. group. generation } each, read-only, to cross to a caller), and rangeOf: an OID, the record { home. low. high } of the first reservation that holds it. That is the deployment's distribution of range reservation records in Phase 0 (§1.1.2: the record resolves an OID to its home and may be cached without becoming stale; §1.2 rule 5, L453; TESSERA v1.6, slice 5m): a leader routes an OID by it, and looks up an OID that no record it holds, its own home's state included, holds; ranges reserved later (a home's RSV) are in no entry of mine. A simulated world keeps one (TesseraWorld directory); a move, which would raise a generation, is not in Phase 0."
Class {
	#name : #TesseraDirectory,
	#superclass : #IdentityObject,
	#instVars : [ 'entries', 'order', 'generation' ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraDirectory class >> new [
	^ super new setUp
]

{ #category : #reading }
TesseraDirectory >> entries [
	"{ home. group. generation } of every home I record, in the order recorded, read-only."
	^ ((order collect: [ :each | { each. (entries at: each) first. (entries at: each) at: 2 } asReadOnlyCopy ]) asArray) asReadOnlyCopy
]

{ #category : #reading }
TesseraDirectory >> generationOf: aHome [
	"aHome's placement generation, or nil when I do not record it."
	^ (entries at: aHome ifAbsent: [ ^ nil ]) at: 2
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
	"Record aHome in group aGroup at my placement generation (§1.1.2's second step), before the group commits its creation, with no record of a reservation (record:group:serials:); refused for a home I record already, whose placement is fixed, and past the profile's bound on homes. Answers the generation."
	^ self record: aHome group: aGroup serials: nil
]

{ #category : #initialization }
TesseraDirectory >> setUp [
	entries := Dictionary new.
	order := OrderedCollection new.
	generation := 1
]

{ #category : #recording }
TesseraDirectory >> record: aHome group: aGroup serials: aRangeOrNil [
	"Record aHome in group aGroup at my placement generation (§1.1.2's second step), before the group commits its creation, with aRangeOrNil, { low. high }, the serials of its OIDs the identity authority reserved to it first, which rangeOf: answers as the reservation's record (TESSERA v1.6, slice 5m); refused for a home I record already, whose placement is fixed, and past the profile's bound on homes. Answers the generation."
	(entries includesKey: aHome) ifTrue: [ ^ TesseraDirectoryRefused new signal: 'home ' , aHome printString , ' is recorded already' ].
	order size >= TesseraProfile homesBound ifTrue: [ ^ TesseraDirectoryRefused new signal: 'at most ' , TesseraProfile homesBound printString , ' homes (Appendix A)' ].
	entries at: aHome put: { aGroup. generation. aRangeOrNil isNil ifTrue: [ nil ] ifFalse: [ { aHome. aRangeOrNil first. aRangeOrNil last } asReadOnlyCopy ] } asReadOnlyCopy.
	order add: aHome.
	^ generation
]

{ #category : #reading }
TesseraDirectory >> rangeOf: anOid [
	"The record { home. low. high } of the first reservation I record that holds anOid, or nil where none does (record:group:serials:; §1.1.2; §1.2 rule 5, L453; TESSERA v1.6, slice 5m). The port reserves a home's OIDs under its key (ADR-T01 B.4), so a record of aHome holds the OIDs of aHome's key whose serials lie from low to high."
	| home serial range |
	home := TesseraOids homeOf: anOid.
	serial := TesseraOids serialOf: anOid.
	range := (entries at: home ifAbsent: [ ^ nil ]) at: 3.
	range ifNil: [ ^ nil ].
	^ (serial between: (range at: 2) and: (range at: 3)) ifTrue: [ range ] ifFalse: [ nil ]
]

{ #category : #initialization }
TesseraDirectory >> inLineage: aLineage [
	"I am the directory of recovery lineage aLineage, before I record anything. A restoration needs placement generations above every one of the lineage before (§6.4.3, step 1). No home moves in Phase 0, so that each has one generation in a lineage, and the lineage's number serves, which the authority reserves with the lineage."
	order isEmpty ifFalse: [ ^ TesseraDirectoryRefused new signal: 'homes are recorded already' ].
	generation := aLineage
]
