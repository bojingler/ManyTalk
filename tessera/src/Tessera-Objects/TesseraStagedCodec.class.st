"I make the copies a turn reads of the objects staged for its attempt (TESSERA §1.2 rules 5 and 7; TM5's slice 5b4): from their canonical versions, in two passes as applyAll: installs — every copy made, then every field filled — but into copies of my own (copies, OID → copy), never into the home's table. A stored reference resolves to the copy of a staged object, to the home's own published object where it names one of the turn's home (rule 5: a member may lead to the stager's home), and otherwise to a stand-in, whose messages the turn decides like any other's. The copies are the home's to guard: the commit refuses a turn that wrote into one (TesseraHome violationAtCommit:changed:), and the home's codec encodes one held in a field as its object's stored reference (TesseraObjectCodec foreign:)."
Class {
	#name : #TesseraStagedCodec,
	#superclass : #TesseraObjectCodec,
	#instVars : [ 'copies' ],
	#category : 'Tessera-Objects'
}

{ #category : #copying }
TesseraStagedCodec >> copiesOf: someVersions [
	"The copies of someVersions, each a decoded version of another home's object, by OID: made first, then filled, so that they may refer to each other in any order."
	copies := Dictionary new.
	someVersions do: [ :version | | indexed |
		indexed := TesseraObjectVersions indexedOf: version.
		copies
			at: (TesseraObjectVersions oidOf: version)
			put: (self newInstanceOf: (self classForOid: (TesseraObjectVersions classOidOf: version)) size: (indexed ifNil: [ 0 ] ifNotNil: [ :some | some size ]) oid: (TesseraObjectVersions oidOf: version)) ].
	self fillAll: someVersions into: [ :version | copies at: (TesseraObjectVersions oidOf: version) ].
	^ copies
]

{ #category : #applying }
TesseraStagedCodec >> valueOf: aStructure [
	"A field's value in a copy: a staged object's copy, an object of the turn's home, or a stand-in of anything else."
	| oid |
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first = 6 ] ]) ifFalse: [ ^ TesseraValues valueOf: aStructure ].
	oid := aStructure at: 2.
	(copies includesKey: oid) ifTrue: [ ^ copies at: oid ].
	(table isOwnOid: oid) ifTrue: [ (table objectAt: oid) ifNotNil: [ :resident | ^ resident ] ].
	^ RemoteStandIn for: TesseraObject oid: oid timeline: timeline
]

{ #category : #copying }
TesseraStagedCodec >> foreignMap [
	"Each copy mapped to the OID of the object it copies (TesseraTurn foreign, TesseraObjectCodec foreign:)."
	| map |
	map := IdentityDictionary new.
	copies keysAndValuesDo: [ :oid :copy | map at: copy put: oid ].
	^ map
]
