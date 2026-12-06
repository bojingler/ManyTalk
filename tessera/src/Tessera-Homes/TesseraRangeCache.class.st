"I am a leader's cache of range reservation records (TESSERA §1.2 rule 5, 'An OID that no home holds', L440: 'An answer that names a home is cached and used as any other'; §1.1.2: a record is immutable and may be cached without becoming stale; TESSERA v1.6, slice 5m), leader memory in the attempt queue (TesseraAttemptQueue ranges). A leader routes a declared OID by the ranges its own home's state holds, then by me, then by the records the deployment distributes — the homes' first reservations, which its port answers from the static directory (TesseraDirectory rangeOf:) and I then keep —, and looks the OID up where none holds it (TesseraHome rangeOf:, noteLookupsFor:). Each record is { home. low. high. answer record }: the serials low to high of that home's OIDs (the port reserves a home's OIDs under its key, ADR-T01 B.4), and the record of the lookup's answer it came from, the identity and epoch of the credential that signed it, under which it was verified (§1.2 rule 5, 'Verification records'), or nil for one the port answered. rangeOf: answers { home. low. high } for an OID a record holds, or nil; add:record: keeps a range, once. No answer of no range is kept: a cache made before an attempt began serves for no such fact, because a range may have been reserved since (L442). dropRefusedBy: a raised floor drops every record whose answer's credential it refuses and answers their ranges, so that the attempts that knew an OID's home from one look it up again (L452; slice 5m2); a record the port answered has no answer to refuse."
Class {
	#name : #TesseraRangeCache,
	#superclass : #IdentityObject,
	#instVars : [ 'records' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraRangeCache class >> new [
	^ super new setUp
]

{ #category : #recording }
TesseraRangeCache >> add: aRange record: anAnswerRecord [
	"Keep aRange, { home. low. high }, which a lookup's answer named under anAnswerRecord, unless I hold it already."
	| range |
	range := self rangeOfRecord: aRange.
	(records anySatisfy: [ :each | (self rangeOfRecord: each) = range ]) ifTrue: [ ^ self ].
	records add: { range first. range at: 2. range at: 3. anAnswerRecord } asReadOnlyCopy
]

{ #category : #recording }
TesseraRangeCache >> dropRefusedBy: aFloor [
	"Drop every record whose answer's credential aFloor refuses (§1.2 rule 5, 'When the floor refuses one': 'A lookup's answer that named a home takes with it the range that the leader cached from it'; L452; slice 5m2), and answer their ranges, { home. low. high } each. A record the port answered from the deployment's records came with no answer, and no floor takes it."
	| refused |
	refused := records select: [ :each | each last notNil and: [ aFloor refusesRecord: each last ] ].
	refused isEmpty ifTrue: [ ^ #() ].
	records := records reject: [ :each | refused includes: each ].
	^ (refused collect: [ :each | self rangeOfRecord: each ]) asArray asReadOnlyCopy
]

{ #category : #reading }
TesseraRangeCache >> rangeOf: anOid [
	"{ home. low. high } of the record I hold whose range holds anOid, or nil."
	| home serial |
	home := TesseraOids homeOf: anOid.
	serial := TesseraOids serialOf: anOid.
	^ self rangeOfRecord: (records detect: [ :each | each first = home and: [ serial between: (each at: 2) and: (each at: 3) ] ] ifNone: [ ^ nil ])
]

{ #category : #reading }
TesseraRangeCache >> ranges [
	"{ home. low. high } of every record I hold, in the order added, read-only."
	^ (records collect: [ :each | self rangeOfRecord: each ]) asArray asReadOnlyCopy
]

{ #category : #initialization }
TesseraRangeCache >> setUp [
	records := OrderedCollection new
]

{ #category : #reading }
TesseraRangeCache >> size [
	^ records size
]

{ #category : #private }
TesseraRangeCache >> rangeOfRecord: aRecord [
	"{ home. low. high } of aRecord (or of a range given as one), read-only."
	^ { aRecord first. aRecord at: 2. aRecord at: 3 } asReadOnlyCopy
]
