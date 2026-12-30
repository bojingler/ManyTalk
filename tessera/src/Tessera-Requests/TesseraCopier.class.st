"I make the copies of TESSERA's remote objects that the kernel routes to TesseraObject class >> remoteCopyOf:mode:in: (ADR-T01 D.11; the decisions T53 to T57), and I keep what one deep copy has read.

Outside any transaction. Mode #deep, a stand-in's deepCopy (T53): one strict query of the port's snapshot operation at the object's home (TesseraRecords snapshotSelector) answers the SNAP of its graph at one revision; every object of another home it refers to is fetched as the closure bundle of a deeply immutable object from that home (TesseraHome answerFetch:, any replica, unlogged; checked member by member against the bundle's digests and immutable flags), and refused where it is mutable (DeepCopyRefused #mutableRemoteOfOtherHome); everything is decoded into new local objects (TesseraSnapshotDecoder), none remote. Mode #level1, a stand-in's level1Copy (T54): the same snapshot, every object of another home kept as a stand-in of its class, which one query per home names (TesseraRecords classesSelector). Mode #inGraph, a local deep copy meeting a stand-in (T57): a deeply immutable object is fetched and copied in, a mutable one refused (#mutableRemoteInLocalGraph), since the kernel's one pass would read each stand-in at its own revision.

Classes are matched strictly (T55): a snapshot names each class with its instance-variable names, which must be this image's, else #classMissing or #shapeDiffers; a fetched closure's class is found by its class OID (C of [4, name], T14) and checked by its field count, as staging decodes. The fetches of one copy share the staged-byte bound (TesseraProfile stagedBytes), past which #tooLarge, as is a snapshot past the result bound. A home without a route, or one that answers anything but its answer, is #unreachable, transient. Each refusal is a DeepCopyRefused with its reason, a subject that is a value (a TesseraQualifiedReference, a class name, a size) and whether a retry may help (T56).

One copier serves one deep copy: it keeps itself in the deep copy's dictionary under that dictionary (copies at: copies, where RemoteStandIn >> deepCopyIn: reads the mark of a level1 copy, which never asks a route), so that every stand-in the copy meets decodes into the same objects, per timeline, and the copy keeps the originals' sharing. I am allocated where the deep copy is, as its map and its copies are (D180): while allocateDuring: selects a shared region, I, my decoders and the copies are the region's objects, so neither I nor they hold an ordinary block, which no object of a shared region may hold (Foundation §4.14.5, BoundaryViolation): a decoder asks me for an object of another home by message (outsideObjectOf:timeline:).

Inside a transaction a stand-in's object is asked for by a TesseraCopyRead. In a TESSERA turn — a request's evaluation or a strict query's — a stand-in reaches only what was staged for the attempt (§1.2 rule 7): the turn answers the staged copy of a declared deeply immutable object, which is deep-copied as a local object, or rejects the turn as any send to the object would (#notStaged, the turn's UndeclaredRead or CrossHomeTransaction). In any other transaction, an application's Transaction atomic: around a deep copy, the object's home cannot be asked, sends to actors being refused there: #insideTransaction, permanent; the copy succeeds outside the transaction."
Class {
	#name : #TesseraCopier,
	#superclass : #IdentityObject,
	#instVars : [ 'copies', 'decoders', 'standIns', 'fetched', 'classes', 'known', 'budget' ],
	#category : 'Tessera-Requests'
}

{ #category : #copying }
TesseraCopier class >> copyOf: aStandIn mode: aSymbol in: someCopies [
	"The copy of the remote object aStandIn names, in mode #deep, #level1 or #inGraph (TesseraObject class >> remoteCopyOf:mode:in:), recorded in someCopies, the deep copy's dictionary."
	Transaction isActive ifTrue: [ ^ self stagedCopyOf: aStandIn in: someCopies ].
	^ (self of: someCopies) copyOf: aStandIn mode: aSymbol
]

{ #category : #copying }
TesseraCopier class >> of: someCopies [
	"The copier someCopies keeps under itself, a new one the first time."
	| found |
	found := someCopies at: someCopies ifAbsent: [ nil ].
	(found isKindOf: self) ifTrue: [ ^ found ].
	^ someCopies at: someCopies put: (self new setCopies: someCopies)
]

{ #category : #copying }
TesseraCopier class >> stagedCopyOf: aStandIn in: someCopies [
	"Inside a transaction. In a TESSERA turn: the deep copy of what the turn answers for aStandIn's object (TesseraCopyRead, handled as a TesseraStagedRead), a staged copy of a declared deeply immutable object; the turn rejects any other as it rejects a send to it. In any other transaction, an application's around a deep copy, the object's home cannot be asked: #insideTransaction, permanent."
	| reference outcome received |
	reference := TesseraQualifiedReference timeline: aStandIn timeline oid: aStandIn oid.
	outcome := TesseraTurn ask: (TesseraCopyRead timeline: aStandIn timeline oid: aStandIn oid selector: #yourself).
	outcome first = #outsideTurn ifTrue: [
		^ DeepCopyRefused
			signalReason: #insideTransaction
			subject: reference
			transient: false
			text: 'a remote object is not copied inside a transaction that is not a TESSERA turn: its home cannot be asked there (ADR-T01 D.11)' ].
	received := outcome first = #unchanged ifTrue: [ aStandIn ] ifFalse: [ outcome last ].
	(received == aStandIn or: [ (TesseraValues is: received kindOf: RemoteObject) and: [ received isRemote ] ]) ifTrue: [
		^ DeepCopyRefused
			signalReason: #notStaged
			subject: reference
			transient: false
			text: 'inside a turn only a staged deeply immutable object is copied (ADR-T01 D.11)' ].
	^ someCopies at: aStandIn put: (received deepCopyIn: someCopies)
]

{ #category : #classes }
TesseraCopier >> admit: someEntries [
	"T55: each class a snapshot names, [classOid, name, names], admitted when this image's class of that name has that class OID and those instance-variable names in order (none for a kernel collection); else #classMissing or #shapeDiffers, permanent."
	someEntries do: [ :entry | | name class |
		name := (entry at: 2) utf8Decoded asSymbol.
		class := self classNamed: name.
		(class notNil and: [ (TesseraObjectCodec classOidOf: class) = (entry at: 1) ]) ifFalse: [
			^ self refuse: #classMissing subject: name transient: false text: 'this image has no class ' , name , ' of the snapshot' ].
		(self names: (entry at: 3) areThoseOf: class) ifFalse: [
			^ self refuse: #shapeDiffers subject: name transient: false text: 'this image defines ' , name , ' with other instance variables than the snapshot''s' ].
		classes at: (entry at: 1) put: class ]
]

{ #category : #classes }
TesseraCopier >> admitClassOid: aClassOid [
	"A fetched closure's class, found among this image's remote object classes and kernel collections by its class OID (T14); else #classMissing, permanent, naming the class OID."
	(classes includesKey: aClassOid) ifTrue: [ ^ classes at: aClassOid ].
	known ifNil: [
		known := Dictionary new.
		(TesseraObject allSubclasses asArray , TesseraObjectCodec kernelCollectionClasses) do: [ :each | known at: (TesseraObjectCodec classOidOf: each) put: each ] ].
	^ classes at: aClassOid put: (known at: aClassOid ifAbsent: [
		^ self refuse: #classMissing subject: aClassOid transient: false text: 'this image has no class of a fetched object (class OID ' , (TesseraTce hexOf: aClassOid) , ')' ])
]

{ #category : #snapshots }
TesseraCopier >> answerOf: aQuery about: aReference [
	"The value that a strict query answers at the home of the object that aReference names; a refusal for anything else: #tooLarge for a snapshot past the result bound, #rejected for another recorded failure, #unreachable, transient, for no route or a non-authoritative answer."
	| response |
	response := TesseraRouter query: (TesseraTce encode: aQuery) references: #() timeline: aReference timeline home: (TesseraOids homeOf: aReference oid).
	response ifNil: [ ^ self refuse: #unreachable subject: aReference transient: true text: 'no route to the home of ' , aReference printString ].
	response kind == #read ifTrue: [ ^ response value ].
	response kind == #queryFailed ifTrue: [ | detail |
		detail := self failureDetailOf: response.
		(detail isArray and: [ detail size = 2 and: [ detail first = #snapshotTooLarge ] ]) ifTrue: [
			^ self refuse: #tooLarge subject: (detail at: 2) transient: false text: 'the snapshot of ' , aReference printString , ' passes the result bound' ].
		^ self refuse: #rejected subject: aReference transient: false text: 'the home refused the copy of ' , aReference printString ].
	^ self refuse: #unreachable subject: aReference transient: true text: 'the home of ' , aReference printString , ' answered ' , response kind printString
]

{ #category : #classes }
TesseraCopier >> classNamed: aSymbol [
	"This image's remote object class or kernel collection class of that name, or nil."
	| found |
	found := Smalltalk at: aSymbol ifAbsent: [ nil ].
	(TesseraObjectCodec kernelCollectionClasses includes: found) ifTrue: [ ^ found ].
	(found isKindOf: Class) ifFalse: [ ^ nil ].
	(found inheritsFrom: TesseraObject) ifFalse: [ ^ nil ].
	^ found
]

{ #category : #copying }
TesseraCopier >> copyOf: aStandIn mode: aSymbol [
	"The copy of aStandIn's object in aSymbol's mode, recorded in the deep copy's dictionary."
	| copy |
	copy := aSymbol == #inGraph
		ifTrue: [ self immutableCopyOf: aStandIn ]
		ifFalse: [ self snapshotCopyOf: aStandIn level1: aSymbol == #level1 ].
	copies at: aStandIn put: copy.
	^ copy
]

{ #category : #decoding }
TesseraCopier >> decoderOf: aTimeline [
	"The decoder of this copy's objects of aTimeline, which asks me for an object of another home it does not hold (outsideObjectOf:timeline:)."
	^ decoders at: aTimeline ifAbsent: [
		decoders at: aTimeline put: (TesseraSnapshotDecoder classes: classes copier: self timeline: aTimeline) ]
]

{ #category : #snapshots }
TesseraCopier >> failureDetailOf: aResponse [
	"The detail of an application failure's REJ ([21, 1, detail], R7) as a value, else nil."
	| record |
	record := aResponse outcomeRecord.
	(record isArray and: [ record size = 3 and: [ record first = 21 and: [ (record at: 2) = 1 ] ] ]) ifFalse: [ ^ nil ].
	^ [ TesseraValues valueOf: (record at: 3) ] on: TesseraEncodingError do: [ :e | e return: nil ]
]

{ #category : #fetching }
TesseraCopier >> fetch: anOid timeline: aTimeline [
	"A supplier's answer for anOid with the bytes this copy has left (answerFetch:, any replica of its home)."
	| reference |
	reference := self referenceOf: anOid timeline: aTimeline.
	budget > 0 ifFalse: [ ^ self refuse: #tooLarge subject: TesseraProfile stagedBytes transient: false text: 'the copy passes the staged-byte bound fetching ' , reference printString ].
	^ (TesseraRouter fetch: { anOid. budget. 0 } asReadOnlyCopy timeline: aTimeline home: (TesseraOids homeOf: anOid))
		ifNil: [ self refuse: #unreachable subject: reference transient: true text: 'no route to the home of ' , reference printString ]
]

{ #category : #fetching }
TesseraCopier >> fetchClosureOf: anOid timeline: aTimeline into: pending refusing: aReason [
	"Add to pending the versions of anOid's closure that this copy has not yet fetched or decoded, from closure bundles of its home and, for what a bundle omits, of theirs (§1.2 rule 5): anOid must be deeply immutable, else aReason, permanent."
	| waiting seen |
	seen := fetched at: aTimeline ifAbsent: [ fetched at: aTimeline put: Set new ].
	waiting := OrderedCollection with: anOid.
	[ waiting isEmpty ] whileFalse: [ | oid |
		oid := waiting removeFirst.
		((seen includes: oid) or: [ (self decoderOf: aTimeline) includes: oid ]) ifFalse: [
			seen add: oid.
			waiting addAll: (self versionsOf: (self fetch: oid timeline: aTimeline) root: oid timeline: aTimeline into: pending refusing: aReason) ] ]
]

{ #category : #copying }
TesseraCopier >> immutableCopyOf: aStandIn [
	"T57: a deeply immutable object fetched and decoded; a mutable one refused."
	| pending |
	pending := OrderedCollection new.
	self fetchClosureOf: aStandIn oid timeline: aStandIn timeline into: pending refusing: #mutableRemoteInLocalGraph.
	self install: pending timeline: aStandIn timeline.
	^ (self decoderOf: aStandIn timeline) objectAt: aStandIn oid
]

{ #category : #decoding }
TesseraCopier >> install: someVersions timeline: aTimeline [
	"Decode someVersions into the copy's objects of aTimeline, their classes admitted; a version that does not fit its class, #shapeDiffers."
	someVersions do: [ :each | self admitClassOid: (TesseraObjectVersions classOidOf: each) ].
	^ [ (self decoderOf: aTimeline) applyAll: someVersions ]
		on: TesseraEncodingError
		do: [ :e | e return: (self refuse: #shapeDiffers subject: e messageText transient: false text: e messageText) ]
]

{ #category : #'stand-ins' }
TesseraCopier >> keepStandInsOf: someOids home: aHome timeline: aTimeline [
	"Stand-ins of their classes for someOids, objects of aHome, named by one query of the port's classes operation there; of TesseraObject for one under which nothing is published."
	| reference names kept |
	reference := self referenceOf: someOids first timeline: aTimeline.
	names := self
		answerOf: (TesseraRecords queryReceiver: reference operation: (TesseraRecords sendOperation: TesseraRecords classesSelector) arguments: { someOids } declared: #())
		about: reference.
	kept := standIns at: aTimeline ifAbsent: [ standIns at: aTimeline put: Dictionary new ].
	1 to: someOids size do: [ :i | | class |
		class := (names at: i) ifNil: [ TesseraObject ] ifNotNil: [ :name | self classNamed: name ].
		(class notNil and: [ class == TesseraObject or: [ class inheritsFrom: TesseraObject ] ]) ifFalse: [
			^ self refuse: #classMissing subject: (names at: i) transient: false text: 'this image has no class of ' , (self referenceOf: (someOids at: i) timeline: aTimeline) printString ].
		kept at: (someOids at: i) put: (RemoteStandIn for: class oid: (someOids at: i) timeline: aTimeline) ]
]

{ #category : #'stand-ins' }
TesseraCopier >> keepStandInsOf: someOids timeline: aTimeline [
	"T54: a stand-in of its class for each object of another home a level1 copy keeps, the classes named by one query per home and per TesseraProfile classesPerQuery OIDs."
	| byHome |
	byHome := Dictionary new.
	someOids do: [ :each | (byHome at: (TesseraOids homeOf: each) ifAbsent: [ byHome at: (TesseraOids homeOf: each) put: OrderedCollection new ]) add: each ].
	byHome keysAndValuesDo: [ :home :oids |
		1 to: oids size by: TesseraProfile classesPerQuery do: [ :start |
			self keepStandInsOf: (oids asArray copyFrom: start to: (start + TesseraProfile classesPerQuery - 1 min: oids size)) home: home timeline: aTimeline ] ]
]

{ #category : #classes }
TesseraCopier >> names: someNames areThoseOf: aClass [
	"Whether someNames, UTF-8 bytes, are aClass's instance-variable names in order; a kernel collection has none in a snapshot."
	| own |
	own := (TesseraObjectCodec kernelCollectionClasses includes: aClass)
		ifTrue: [ #() ]
		ifFalse: [ (Behavior allInstanceVariableNamesOf: aClass) asArray ].
	own size = someNames size ifFalse: [ ^ false ].
	1 to: own size do: [ :i | (own at: i) asString utf8Encoded = (someNames at: i) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #decoding }
TesseraCopier >> outsideObjectOf: anOid timeline: aTimeline [
	"What a field referring to anOid, an object of another home this copy did not decode, holds: its stand-in in a level1 copy; else a refusal."
	^ (standIns at: aTimeline ifAbsent: [ Dictionary new ]) at: anOid ifAbsent: [
		self refuse: #mutableRemoteOfOtherHome subject: (self referenceOf: anOid timeline: aTimeline) transient: false text: 'the copy reaches ' , (self referenceOf: anOid timeline: aTimeline) printString , ', which it could not copy' ]
]

{ #category : #refusing }
TesseraCopier >> referenceOf: anOid timeline: aTimeline [
	^ TesseraQualifiedReference timeline: aTimeline oid: anOid
]

{ #category : #refusing }
TesseraCopier >> refuse: aReason subject: aValue transient: aBoolean text: aString [
	^ DeepCopyRefused signalReason: aReason subject: aValue transient: aBoolean text: aString
]

{ #category : #initialization }
TesseraCopier >> setCopies: someCopies [
	copies := someCopies.
	decoders := Dictionary new.
	standIns := Dictionary new.
	fetched := Dictionary new.
	classes := Dictionary new.
	budget := TesseraProfile stagedBytes
]

{ #category : #copying }
TesseraCopier >> snapshotCopyOf: aStandIn level1: aBoolean [
	"T53 and T54: the snapshot of aStandIn's graph at its home, its classes admitted, the objects of other homes it refers to fetched (deep) or kept as stand-ins (level1), decoded."
	| record pending |
	record := self snapshotOf: aStandIn.
	self admit: (record at: 4).
	pending := OrderedCollection new.
	aBoolean
		ifTrue: [ self keepStandInsOf: (record at: 6) timeline: aStandIn timeline ]
		ifFalse: [ (record at: 6) do: [ :each | self fetchClosureOf: each timeline: aStandIn timeline into: pending refusing: #mutableRemoteOfOtherHome ] ].
	pending addAll: (record at: 5).
	self install: pending timeline: aStandIn timeline.
	^ (self decoderOf: aStandIn timeline) objectAt: (record at: 3)
]

{ #category : #snapshots }
TesseraCopier >> snapshotOf: aStandIn [
	"The SNAP of aStandIn's graph, answered by a strict query of the port's snapshot operation at its home."
	| bytes |
	bytes := self
		answerOf: (TesseraRecords queryReceiver: aStandIn operation: (TesseraRecords sendOperation: TesseraRecords snapshotSelector) arguments: #() declared: #())
		about: (self referenceOf: aStandIn oid timeline: aStandIn timeline).
	^ [ TesseraRecords checkSnapshot: (TesseraTce decode: bytes) ]
		on: TesseraEncodingError
		do: [ :e | e return: (self refuse: #malformed subject: e messageText transient: false text: 'the home answered no snapshot: ' , e messageText) ]
]

{ #category : #fetching }
TesseraCopier >> versionsOf: aBundle root: anOid timeline: aTimeline into: pending refusing: aReason [
	"Check a supplier's answer for anOid and add its members' versions to pending; answer the OIDs it omits. Each member must be an item sent, of the digest the bundle names, immutable; the bundle of anOid's home and of aTimeline."
	| reference root |
	reference := self referenceOf: anOid timeline: aTimeline.
	(aBundle isDeclined or: [ aBundle hasObjects not and: [ aBundle isNothingPublished not ] ]) ifTrue: [
		^ self refuse: #unreachable subject: reference transient: true text: 'no replica of the home answered for ' , reference printString ].
	aBundle isNothingPublished ifTrue: [ ^ self refuse: #notPublished subject: reference transient: false text: 'nothing is published as ' , reference printString ].
	(aBundle home = (TesseraOids homeOf: anOid) and: [ aBundle timeline = aTimeline ]) ifFalse: [
		^ self refuse: #unverified subject: reference transient: false text: 'an answer for ' , reference printString , ' of another home' ].
	root := aBundle items detect: [ :each | (each at: 2) = anOid ] ifNone: [ nil ].
	root ifNil: [ ^ self refuse: #unverified subject: reference transient: false text: 'an answer for ' , reference printString , ' without it' ].
	root first = 2 ifTrue: [ ^ self refuse: aReason subject: reference transient: false text: reference printString , ' is mutable: its state cannot be read with the rest of the copy at one revision (ADR-T01 D.11)' ].
	root first = 3 ifTrue: [ ^ self refuse: #tooLarge subject: (root at: 4) transient: false text: reference printString , ' does not fit what the copy has left of the staged-byte bound' ].
	aBundle members do: [ :bytes | | version item |
		version := TesseraTce decode: bytes.
		item := aBundle items detect: [ :each | each first = 1 and: [ (each at: 2) = (TesseraObjectVersions oidOf: version) ] ] ifNone: [ nil ].
		(item notNil and: [ (TesseraSha384 digestOf: bytes) = (item at: 4) and: [ TesseraObjectVersions isImmutable: version ] ]) ifFalse: [
			^ self refuse: #unverified subject: reference transient: false text: 'a member of the answer for ' , reference printString , ' that its digest or flag does not verify' ].
		budget := budget - bytes size - TesseraProfile factCharge.
		pending add: version ].
	^ aBundle omitted
]
