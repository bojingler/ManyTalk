"I am a voter's durable state in files (the TESSERA session's TM3 design, slice 3b; TESSERA §2.1, §7.3), TesseraMemoryStore's protocol over a disk: the class SystemData, whose data directory a process is granted (hood item H5), or any object with its class-side protocol (TesseraMemoryDisk in the tests). Under my prefix (raft by default) I keep the term-and-vote record in two copies, vote-1 and vote-2, each replaced atomically, the first before the second, the log as segment files log/<first index in 12 digits>, a new one begun when the next record would take the last one past segmentBytes, and the latest full checkpoint of each home of my group (§5.1; TM4's slice 4b, a file per home since TM5's slice 5a1) in the file checkpoints/<the home's canonical encoding in hex>, each replaced atomically: a record of { home. cut. C. content }, read back and verified before its manifest { home. cut. C } is reported (checkpointManifestOf:; checkpointManifest and checkpointBytes name the copy of a group's one home), and verified again on open and whenever its content is read (checkpointBytesOf:); a damaged copy is neither reported nor loaded. TM4's one file checkpoint is no longer read (none was deployed). My log may begin after a base (TM4's slice 4b2), kept with its entry's term in the file base, a record replaced atomically before any segment goes: compactThrough:by: drops the entries through a cut that the copy of every home of my group covers (homes:, as the node tells me them; coveredCut), and never further (§2.4, L1015), deleting the segments wholly at or below the base; installSnapshot:cut:term:by: takes a leader's checkpoints in place of the entries I lack. On open, records at or below the base are read and verified but not served, segments wholly below it are deleted, and a log that does not reach the base, a base that no verified copy covers or that a copy's cut lies before, or a damaged copy where the log begins after a base, stops me: the prefix is gone, and nothing stands in for it.

For fencing mechanism 3 (§6.4.3, 'Across a restart'; TM4's slice 4f2) each log record holds, beside its entry, the term of the leader from which the voter accepted it (append:acceptedIn:by:, acceptedTermAt:), and the file eligible holds the voter's record of eligibility { logIndex. logTerm. term. vote } and, as its fifth field, how far the voter knew my log to be committed (recordEligibility:committed:by:, commitPosition; TM9's slice 9a1; a file of four fields, written before, names none), replaced atomically, which the voter writes only after the validation it records; a truncation lowers it first to the entry before the cut, a snapshot that drops every entry to the cut, and a rebuild deletes it. Without the file nothing is eligible after a restart until the voter validates again; a damaged one stops me, as a damaged base does.

A record is its body's length in four bytes, the most significant first, the first 8 bytes of their checksum, the body — the canonical encoding (TCE-1) of an entry's seven fields, its own checksum among them, followed by its term of acceptance, of { term. vote. epoch }, with a fourth field while the voter restores its log after a rebuild (isRestoring), of { base. baseTerm }, with a third while a leader's checkpoint takes the log's place (installSnapshot:cut:term:by:), of { logIndex. logTerm. term. vote }, with a fifth, the commit position, once the voter knows one, or of a checkpoint's four fields — and the body's checksum C (16 bytes); a vote that is #abstain is written as its UTF-8 bytes. A log record of seven fields alone, as slice 3b wrote them, is refused (none was deployed). An append is synced before it is acknowledged. I verify every record I read, on open and whenever an entry is asked for. On open, a record cut short at the end of the last segment — what a process killed in an append leaves, never acknowledged — is cut away (§7.3). Any other damage stops me, at the tail too, since a torn write cannot be told from damage to the last acknowledged record and only stopping is safe: a failed checksum, an undecodable record, an entry out of place, a short record before the end, a damaged or missing copy of the term and vote, a damaged base or record of eligibility. Stopped, I serve nothing (TesseraLogFault) until rebuilt from the node's peers (§2.1: never skip, truncate or guess). rebuild keeps the term and vote of an intact copy, so that the node never votes twice in a term, and refuses when neither copy is intact; it drops the checkpoints, the base and the record of eligibility with the log. One writer at a time within the process (attach:, detach:); two processes over one data directory are outside the fault budget (§2.1), and a deployment gives each node its own. withholdCheckpoints: takes checkpoint storage away for §7.3's case. The bytes of my checkpoints are not in used, but a checkpoint is refused past the quota with the entries and the other homes' copies (§2.4)."
Class {
	#name : #TesseraFileStore,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'disk', 'prefix', 'segmentBytes', 'quota', 'writer', 'segments', 'tailSize', 'locations', 'term', 'vote', 'epoch', 'voteKnown', 'used', 'fault', 'checkpoints', 'withheld', 'base', 'baseHomes', 'baseTerm', 'eligibility', 'committed', 'homes', 'restoring', 'storageId', 'begunWhole' ],
	#category : 'Tessera-Store'
}

{ #category : #records }
TesseraFileStore class >> bodyOf: anEntry [
	"The body of anEntry's log record accepted in its own term (a leader's entry, or a journal's): bodyOf:acceptedIn:."
	^ self bodyOf: anEntry acceptedIn: anEntry term
]

{ #category : #records }
TesseraFileStore class >> bodyOfRecord: aRecord [
	"The body of a whole record, or nil when its header, its length or its checksum fails."
	| length body |
	aRecord size < self overhead ifTrue: [ ^ nil ].
	length := self lengthOf: (aRecord copyFrom: 1 to: 12).
	(length notNil and: [ aRecord size = (length + self overhead) ]) ifFalse: [ ^ nil ].
	body := aRecord copyFrom: 13 to: 12 + length.
	(self checksumOf: body size: 16) = (aRecord copyFrom: 13 + length to: aRecord size) ifFalse: [ ^ nil ].
	^ body
]

{ #category : #records }
TesseraFileStore class >> bodyOfTerm: aTerm vote: aVote epoch: anEpoch restoring: aStage [
	"The canonical encoding of the term-and-vote record, a vote that is a Symbol (#abstain) by its UTF-8 bytes, since the canonical encoding has no Symbol; a fourth field after a rebuild (isRestoring), 1 while its files are let go, 2 while the voter restores its log."
	| fields |
	fields := { aTerm. (aVote isSymbol ifTrue: [ aVote asString utf8Encoded ] ifFalse: [ aVote ]). anEpoch }.
	^ TesseraTce encode: (aStage = 0 ifTrue: [ fields ] ifFalse: [ (fields , { aStage }) asArray ])
]

{ #category : #records }
TesseraFileStore class >> checksumOf: someBytes size: aCount [
	"The first aCount bytes of H (SHA-384), whose first 16 are C (edition 18, R0)."
	^ (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: aCount
]

{ #category : #records }
TesseraFileStore class >> entryOfRecord: aRecord [
	"The entry a whole log record holds, verified (acceptedEntryOfRecord:); nil when anything fails."
	^ (self acceptedEntryOfRecord: aRecord) ifNotNil: [ :pair | pair first ]
]

{ #category : #records }
TesseraFileStore class >> headerOf: aSize [
	"A record's header: aSize, its body's length, in four bytes, the most significant first, and the first 8 bytes of their checksum, so that a damaged length is found before it is used."
	| length |
	length := ByteArray withAll: { (aSize bitShift: -24) bitAnd: 255. (aSize bitShift: -16) bitAnd: 255. (aSize bitShift: -8) bitAnd: 255. aSize bitAnd: 255 }.
	^ TesseraByteWriter join: { length. self checksumOf: length size: 8 }
]

{ #category : #paths }
TesseraFileStore class >> isSegmentName: aString [
	^ aString size = 12 and: [ aString allSatisfy: [ :each | each isDigit ] ]
]

{ #category : #records }
TesseraFileStore class >> lengthOf: aHeader [
	"The body length a header of 12 bytes gives, or nil when its check fails."
	| length |
	length := aHeader copyFrom: 1 to: 4.
	(self checksumOf: length size: 8) = (aHeader copyFrom: 5 to: 12) ifFalse: [ ^ nil ].
	^ ((((length at: 1) * 256) + (length at: 2)) * 256 + (length at: 3)) * 256 + (length at: 4)
]

{ #category : #'instance creation' }
TesseraFileStore class >> node: aNode disk: aDisk prefix: aName segmentBytes: aSize quota: aByteCount [
	"A store of aNode's under the directory aName of aDisk, opened (recovered) at once."
	^ self new setNode: aNode disk: aDisk prefix: aName segmentBytes: aSize quota: aByteCount
]

{ #category : #'instance creation' }
TesseraFileStore class >> retainedVoter: aNode storage: anId disk: aDisk prefix: aName [
	"The voter of a fenced lineage whose directory is retained under aName on aDisk (TesseraRetainedVoter; §6.4.3, §6.4.4; TM9's slice 9e1), read without writing a byte of it (TesseraRetainedDisk). A directory without any copy of the term-and-vote record is one that was wiped, or never a voter's: every voter writes that record before it does anything else, so it counts as a voter that could not be read, and never as one that holds nothing.

	anId is the storage's identity on which the identity authority gave that voter its leases (T79). Where the directory has another one, the voter's process was started again over a disk that had been emptied: it wrote a vote and an identity, got no lease and took part in nothing, and what it lacks shows nothing (#anotherStorage; §6.4.3: wiped is not empty). nil, where the authority recorded none, is another storage too. A store whose base record does not name the homes it rests on (one of a version before TM9) cannot say that a checkpoint is missing, and counts as not read (#homesUnknown). Whether the directory stands as its voter left it is otherwise the deployment's record to say."
	| votes store |
	votes := #('/vote-1' '/vote-2') collect: [ :each | aDisk sizeOf: aName , each ].
	(votes allSatisfy: [ :each | each isNil ]) ifTrue: [ ^ TesseraRetainedVoter node: aNode unread: #wiped ].
	store := self node: aNode disk: (TesseraRetainedDisk on: aDisk) prefix: aName segmentBytes: 8388608 quota: SmallInteger maxVal.
	store isStopped ifFalse: [
		(anId notNil and: [ store storageId = anId ]) ifFalse: [ ^ TesseraRetainedVoter node: aNode unread: #anotherStorage ].
		(store base > 0 and: [ store baseHomes isNil ]) ifTrue: [ ^ TesseraRetainedVoter node: aNode unread: #homesUnknown ] ].
	^ TesseraRetainedVoter node: aNode store: store
]

{ #category : #'instance creation' }
TesseraFileStore class >> node: aNode disk: aDisk quota: aByteCount [
	"A store under the prefix raft, with segments of 8 MiB, opened (recovered) at once."
	^ self node: aNode disk: aDisk prefix: 'raft' segmentBytes: 8388608 quota: aByteCount
]

{ #category : #records }
TesseraFileStore class >> overhead [
	"The bytes of a record beside its body: the header's 12 and the checksum's 16."
	^ 28
]

{ #category : #records }
TesseraFileStore class >> recordOf: aBody [
	"A record: its header, aBody, and aBody's checksum C, joined by primitive copies (TesseraByteWriter join:)."
	^ TesseraByteWriter join: { self headerOf: aBody size. aBody. self checksumOf: aBody size: 16 }
]

{ #category : #paths }
TesseraFileStore class >> segmentNameOf: anIndex [
	"The name of the segment whose first entry is anIndex: its 12 decimal digits."
	| digits |
	digits := anIndex printString.
	^ ('000000000000' copyFrom: 1 to: 12 - digits size) , digits
]

{ #category : #records }
TesseraFileStore class >> voteOfRecord: aRecord [
	"{ term. vote. epoch. restoring } that a whole term-and-vote record holds, verified; nil when anything fails."
	| body fields |
	body := self bodyOfRecord: aRecord.
	body isNil ifTrue: [ ^ nil ].
	fields := [ TesseraTce decode: body ] on: Error do: [ :e | nil ].
	((fields isKindOf: Array) and: [ (fields size = 3 or: [ fields size = 4 and: [ (fields at: 4) = 1 or: [ (fields at: 4) = 2 ] ] ]) and: [ (fields at: 1) isInteger and: [ (fields at: 3) isInteger ] ] ]) ifFalse: [ ^ nil ].
	^ { fields at: 1. ((fields at: 2) = 'abstain' utf8Encoded ifTrue: [ #abstain ] ifFalse: [ fields at: 2 ]). fields at: 3. fields size = 4 ifTrue: [ fields at: 4 ] ifFalse: [ 0 ] }
]

{ #category : #writers }
TesseraFileStore >> attach: anIncarnation [
	"anIncarnation becomes the one writer; another while one is attached is refused (§2.1: two processes acting as one voter are outside the fault budget)."
	(writer notNil and: [ writer ~= anIncarnation ]) ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has a writer attached already' ].
	writer := anIncarnation.
	^ anIncarnation
]

{ #category : #faults }
TesseraFileStore >> checkReadable [
	fault notNil ifTrue: [ ^ TesseraLogFault new signal: fault ]
]

{ #category : #writers }
TesseraFileStore >> checkWriter: anIncarnation [
	self checkReadable.
	writer = anIncarnation ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' is written by its attached writer alone' ]
]

{ #category : #writers }
TesseraFileStore >> detach: anIncarnation [
	"The writer's process ended (a crash): what it wrote stays."
	writer = anIncarnation ifTrue: [ writer := nil ].
	^ anIncarnation
]

{ #category : #accessing }
TesseraFileStore >> disk [
	^ disk
]

{ #category : #log }
TesseraFileStore >> drop: aPath [
	"Empty the file at aPath, synced, then delete it: a delete that a crash undoes leaves an empty file, which open deletes."
	disk truncate: aPath to: 0.
	disk delete: aPath
]

{ #category : #log }
TesseraFileStore >> entriesFrom: anIndex [
	"The entries from anIndex on, each verified as it is read; from at or below my base they are gone (TesseraLogCompacted). Once stopped I answer none, and do not say that there are none: a journal damaged in its first record is not an empty one."
	self checkReadable.
	^ ((anIndex to: self lastIndex) collect: [ :i | self entryAt: i ]) asArray
]

{ #category : #log }
TesseraFileStore >> entryAt: anIndex [
	"The entry at anIndex, read and verified (§2.1): one that fails stops me; one at or below my base was dropped with the prefix (TesseraLogCompacted)."
	^ (self acceptedEntryAt: anIndex) first
]

{ #category : #accessing }
TesseraFileStore >> epoch [
	^ epoch
]

{ #category : #accessing }
TesseraFileStore >> fault [
	"Why I stopped, or nil."
	^ fault
]

{ #category : #accessing }
TesseraFileStore >> isStopped [
	^ fault notNil
]

{ #category : #log }
TesseraFileStore >> lastIndex [
	"The index of my last entry, my base when none follows it."
	^ base + locations size
]

{ #category : #log }
TesseraFileStore >> lastTerm [
	"The term of the last entry; when none follows my base, the base's (0 for an empty log)."
	^ locations isEmpty ifTrue: [ baseTerm ] ifFalse: [ (self entryAt: self lastIndex) term ]
]

{ #category : #paths }
TesseraFileStore >> logDirectory [
	^ prefix , '/log'
]

{ #category : #accessing }
TesseraFileStore >> node [
	^ node
]

{ #category : #opening }
TesseraFileStore >> open [
	"Recover from the disk (§7.3): the two copies of the term-and-vote record, the log's base, then every segment of the log, each record read and verified, then the checkpoints, each verified (openCheckpoints), then the record of eligibility. A torn tail of the last segment is cut; any other damage to the log, the record, the base or the record of eligibility stops me (stopWith:), and I serve nothing until rebuilt (§2.1); a damaged checkpoint is held as none, and stops me where my log begins after a base (L1015: the prefix is gone, and nothing stands in for it), as a base does that no verified copy covers or that a copy's cut lies before. A disk with neither copy, no base and no log is a fresh node's: term 0, no vote, epoch 0, written at once; but where the file beside my directory says that I was begun there (begunPath) the files are gone, and I stop. A rebuild or an installation that the process's end cut short is brought to its end first."
	| absent |
	self forget.
	self removeStrayFilesIn: prefix.
	self openBegun.
	absent := self openTermAndVote.
	(fault isNil and: [ restoring = 1 ]) ifTrue: [ self letGo ].
	self openState.
	fault isNil ifTrue: [ self openEligibility ].
	(absent and: [ fault isNil ]) ifTrue: [
		(locations isEmpty and: [ base = 0 ])
			ifTrue: [
				storageId isNil
					ifTrue: [ self writeTerm: 0 vote: nil ]
					ifFalse: [ self stopWith: 'the files of node ' , node printString , ' under ' , prefix , ' are gone, and with them what it acknowledged and voted for: it stops, and must not begin anew' ] ]
			ifFalse: [ self stopWith: 'node ' , node printString , ' has log entries but no term-and-vote record: it stops' ] ].
	(fault isNil and: [ storageId isNil and: [ self isUntouched not ] ]) ifTrue: [
		self stopWith: 'node ' , node printString , ' has a log or a vote under ' , prefix , ' and no identity of its storage, in ' , self begunPath , ' nor in ' , self innerBegunPath , ': it was moved to another disk, or this is a part of a copy; it stops' ].
	(fault isNil and: [ begunWhole not ]) ifTrue: [
		storageId isNil ifTrue: [ storageId := self class newStorageId ].
		self writeBegun ]
]

{ #category : #opening }
TesseraFileStore >> openState [
	"The log's base, the log, and the checkpoints, on which a log that begins after a base rests."
	self openBase.
	self openLog.
	self openCheckpoints.
	(fault isNil and: [ base > 0 and: [ checkpoints isEmpty or: [ checkpoints values inject: false into: [ :any :each | any or: [ (each at: 2) < base ] ] ] ] ]) ifTrue: [
		self stopWith: 'the log of node ' , node printString , ' begins after ' , base printString , ' and no verified checkpoint covers it: it stops' ].
	(fault isNil and: [ baseHomes notNil ]) ifTrue: [
		(baseHomes reject: [ :each | checkpoints includesKey: each ]) do: [ :each |
			self stopWith: 'the log of node ' , node printString , ' begins after ' , base printString , ' and the checkpoint of home ' , each printString , ', on which that rests, is gone: it stops' ] ]
]

{ #category : #opening }
TesseraFileStore >> forget [
	"I hold nothing yet: what a fresh node's directory gives."
	segments := OrderedCollection new.
	locations := OrderedCollection new.
	tailSize := 0.
	used := 0.
	fault := nil.
	term := 0.
	vote := nil.
	epoch := 0.
	restoring := 0.
	voteKnown := false.
	checkpoints := Dictionary new.
	base := 0.
	baseTerm := 0.
	baseHomes := nil.
	eligibility := nil.
	committed := 0.
	storageId := nil.
	begunWhole := false
]

{ #category : #opening }
TesseraFileStore >> openBeside [
	"node:besideVoterOf:prefix:: what the running voter's files hold now. A file that went while I read, whatever the disk says of it, stops me, as damage does."
	self forget.
	[ self openState ] on: Error do: [ :e |
		self stopWith: 'the files of node ' , node printString , ' could not be read beside its voter: ' , (e messageText ifNil: [ e class name asString ]).
		e return: nil ]
]

{ #category : #'instance creation' }
TesseraFileStore class >> node: aNode besideVoterOf: aDisk prefix: aName [
	"What the files of a running voter, under aName on aDisk, hold now: read from another Task while the voter goes on, and without writing a byte of them (TesseraRetainedDisk), so that its loop never waits for a backup (TM9's slice 9g2). I hold the base, the log and the checkpoints, each verified as on open. The term, the vote and the record of eligibility I leave alone: the voter goes on changing them, and no backup holds them.

	The voter may meanwhile compact its log, replace a checkpoint or cut off an end that was not committed. What I read then does not fit together, and I am stopped (isStopped); whoever asked reads again. An entry that I hold is a committed one only if the voter knew it to be so before I began: one read earlier may have been cut off since, and another committed in its place."
	^ self new setNode: aNode beside: aDisk prefix: aName
]

{ #category : #initialization }
TesseraFileStore >> setNode: aNode beside: aDisk prefix: aName [
	node := aNode.
	disk := TesseraRetainedDisk on: aDisk.
	prefix := aName.
	segmentBytes := SmallInteger maxVal.
	quota := SmallInteger maxVal.
	writer := nil.
	withheld := false.
	homes := nil.
	self openBeside
]

{ #category : #opening }
TesseraFileStore >> isUntouched [
	"Whether I hold nothing but what a first start writes before the identity of the storage: a process that ended between the two is still in its first start (open)."
	^ term = 0 and: [ vote isNil and: [ epoch = 0 and: [ restoring = 0 and: [ base = 0 and: [ locations isEmpty and: [ checkpoints isEmpty and: [ eligibility isNil ] ] ] ] ] ] ]
]

{ #category : #opening }
TesseraFileStore >> openBegun [
	"Which storage I am (storageId), from two copies: the file beside my directory (begunPath) and one inside it. Neither exists on a first start, and where neither does beside a log or a vote I stop: whoever moves a node to another disk takes both away from the old one, so that nobody starts it again (open; deploying.md). One that is missing or damaged is written again from the other once I am open (writeBegun), so that no such loss makes an intact voter a stranger to the identity authority; a directory that was emptied leaves the first and is told by the vote that is missing (open). Two that differ, or a damaged one alone, stop me."
	| outer inner |
	outer := self readBegunAt: self begunPath.
	inner := self readBegunAt: self innerBegunPath.
	(outer isNil and: [ inner isNil ]) ifTrue: [ ^ self ].
	storageId := { outer. inner } detect: [ :each | each isKindOf: ByteArray ] ifNone: [
		^ self stopWith: 'the file ' , self begunPath , ' of node ' , node printString , ' fails its checksum or is another node''s, and there is no copy of it: it stops' ].
	((outer isKindOf: ByteArray) and: [ (inner isKindOf: ByteArray) and: [ outer ~= inner ] ]) ifTrue: [
		^ self stopWith: 'the directory ' , prefix , ' of node ' , node printString , ' belongs to another storage than ' , self begunPath , ' says: it stops' ].
	begunWhole := outer = inner
]

{ #category : #opening }
TesseraFileStore >> readBegunAt: aPath [
	"The storage's identity in the copy at aPath, nil without one, #damaged where it fails its checksum or names another node."
	| size body fields |
	size := disk sizeOf: aPath.
	size isNil ifTrue: [ ^ nil ].
	body := self class bodyOfRecord: (self readWhole: aPath size: size).
	fields := body isNil ifFalse: [ [ TesseraTce decode: body ] on: TesseraEncodingError do: [ :e | e return: nil ] ].
	^ ((fields isKindOf: Array) and: [ fields size = 2 and: [ fields first = node and: [ (fields at: 2) isKindOf: ByteArray ] ] ])
		ifTrue: [ fields at: 2 ]
		ifFalse: [ #damaged ]
]

{ #category : #opening }
TesseraFileStore >> writeBegun [
	"Both copies of which storage I am, the inner one first: a stop between the two leaves one that the next start copies."
	| record |
	record := self class recordOf: (TesseraTce encode: { node. storageId }).
	disk replace: self innerBegunPath bytes: record.
	disk replace: self begunPath bytes: record.
	begunWhole := true
]

{ #category : #paths }
TesseraFileStore >> innerBegunPath [
	^ prefix , '/storage'
]

{ #category : #accessing }
TesseraFileStore >> storageId [
	"16 bytes drawn when I was begun, which no other storage has: the identity authority gives a voter's leases to the one storage it had them on before (TesseraAuthority requestLease:at:), so that a voter whose disk is gone does not come back with an empty one as if nothing were missing."
	^ storageId
]

{ #category : #opening }
TesseraFileStore class >> newStorageId [
	"16 bytes of the operating system's entropy."
	| source |
	source := Random new.
	^ ByteArray withAll: (((1 to: 4) inject: OrderedCollection new into: [ :bytes :each | | word |
		word := source nextWord.
		bytes add: (word bitAnd: 255); add: ((word bitShift: -8) bitAnd: 255); add: ((word bitShift: -16) bitAnd: 255); add: ((word bitShift: -24) bitAnd: 255); yourself ]) asArray)
]

{ #category : #paths }
TesseraFileStore >> begunPath [
	"The file beside my directory that says that I was begun there: whoever empties the directory leaves it, and I do not take what is left for a first start (§2.1: a voter whose term and vote are gone could vote twice). It is written once the first record of the term and the vote stands."
	^ prefix , '-begun'
]

{ #category : #opening }
TesseraFileStore >> openLog [
	"Every segment of the log in the order of its first index, each continuing the one before, the first kept at the base + 1 or before it. A segment followed by one that begins at or below the base + 1 holds nothing after the base and is deleted, and so is every segment when the log ends at or below the base (what a crash in a compaction or in a snapshot's installation leaves). An empty segment holds nothing: it is one that was let go (drop:), or one that its first append never reached, and is deleted before I look at which segment is the last, since only there a record may be cut short; one emptied by damage is missed by the next segment or by the record of eligibility. A file a crashed replace left (its name begins with a dot) is deleted; any other entry that is no segment stops me."
	| names var last |
	names := OrderedCollection new.
	(disk list: self logDirectory) do: [ :each |
		(each value not and: [ each key beginsWith: '.' ])
			ifTrue: [ disk delete: self logDirectory , '/' , each key ]
			ifFalse: [
				(each value not and: [ self class isSegmentName: each key ]) ifFalse: [ ^ self stopWith: 'an unknown entry ' , each key printString , ' in the log of node ' , node printString , ': it stops' ].
				(disk sizeOf: self logDirectory , '/' , each key) = 0
					ifTrue: [ disk delete: self logDirectory , '/' , each key ]
					ifFalse: [ names add: each key ] ] ].
	last := 0.
	1 to: names size do: [ :i |
		fault isNil ifTrue: [
			(i < names size and: [ (names at: i + 1) asInteger <= (base + 1) ])
				ifTrue: [ self drop: self logDirectory , '/' , (names at: i) ]
				ifFalse: [ last := self openSegment: (names at: i) last: i = names size after: last ] ] ].
	(fault isNil and: [ segments notEmpty and: [ last <= base ] ]) ifTrue: [
		segments do: [ :each | self drop: (each at: 2) ].
		segments := OrderedCollection new.
		tailSize := 0 ]
]

{ #category : #opening }
TesseraFileStore >> openTermAndVote [
	"Read both copies of the term-and-vote record; answer whether neither exists. A damaged copy, or a missing first copy beside a second, stops me, an intact copy kept for rebuild; a second copy that is missing or behind the first — a crash between the two writes, whose answer was never given — is written again."
	| paths first second |
	paths := self votePaths.
	first := self readVoteAt: paths first.
	second := self readVoteAt: paths last.
	(first isNil and: [ second isNil ]) ifTrue: [ ^ true ].
	(first isKindOf: Array)
		ifTrue: [ self takeVote: first ]
		ifFalse: [ (second isKindOf: Array) ifTrue: [ self takeVote: second ] ].
	(first = #damaged or: [ second = #damaged ]) ifTrue: [
		self stopWith: 'a copy of the term-and-vote record of node ' , node printString , ' fails its checksum: it stops'.
		^ false ].
	first isNil ifTrue: [
		self stopWith: 'the first copy of the term-and-vote record of node ' , node printString , ' is missing: it stops'.
		^ false ].
	(second isNil or: [ (self vote: first equals: second) not ]) ifTrue: [
		disk replace: paths last bytes: (self class recordOf: (self class bodyOfTerm: (first at: 1) vote: (first at: 2) epoch: (first at: 3) restoring: (first at: 4))) ].
	^ false
]

{ #category : #opening }
TesseraFileStore >> readVoteAt: aPath [
	"The copy at aPath: nil when there is none, #damaged when it fails, else { term. vote. epoch }."
	| size triple |
	size := disk sizeOf: aPath.
	size isNil ifTrue: [ ^ nil ].
	triple := self class voteOfRecord: (self readWhole: aPath size: size).
	^ triple isNil ifTrue: [ #damaged ] ifFalse: [ triple ]
]

{ #category : #opening }
TesseraFileStore >> readWhole: aPath size: aSize [
	"The first aSize bytes of the file at aPath, read in parts of at most 16 MiB and joined by primitive copies (TesseraByteWriter join:)."
	| parts var offset |
	parts := OrderedCollection new.
	offset := 0.
	[ offset < aSize ] whileTrue: [ | part |
		part := disk read: aPath from: offset count: (aSize - offset min: 16777216).
		part isEmpty ifTrue: [ ^ TesseraByteWriter join: parts ].
		parts add: part.
		offset := offset + part size ].
	^ TesseraByteWriter join: parts
]

{ #category : #faults }
TesseraFileStore >> rebuild [
	"Empty the log, its base, the record of eligibility and the checkpoints for a catch-up from the node's peers, under the node's identity, the epoch counted (§2.1), so that a rebuilt voter is told apart from a disk reverted to an earlier state. A rebuild restores the log and state alone: the term and vote are the node's own, and stay as an intact copy of their record holds them, so that the node never votes twice in a term (§2.1 L904). With neither copy intact the terms it voted in are unknown: it votes no more under its membership and rejoins only as a new voter, by a change of configuration (L904; TESSERA v1.6, slice 5p), and I refuse (TesseraStoreRefused), staying stopped: the node needs its operator. I refuse too without the identity of my storage: the identity authority would give a voter without it no lease. The homes of my group stay: they are the group's, not my state."
	voteKnown ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no intact copy of its term and vote: it votes no more under its membership, and rejoins only as a new voter' ].
	storageId isNil ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no identity of its storage: it was moved to another disk, or this is a part of a copy, and it is not rebuilt here' ].
	fault := nil.
	writer := nil.
	epoch := epoch + 1.
	restoring := 1.
	self writeTerm: term vote: vote.
	self letGo.
	^ epoch
]

{ #category : #faults }
TesseraFileStore >> letGo [
	"The second half of a rebuild, begun again where the process ended in it (open): every file but the term and the vote goes, and then the record says that it is done."
	(disk sizeOf: self eligibilityPath) ifNotNil: [ :size | self drop: self eligibilityPath ].
	(disk list: self logDirectory) do: [ :each | each value ifFalse: [ self drop: self logDirectory , '/' , each key ] ].
	(disk list: self checkpointDirectory) do: [ :each | each value ifFalse: [ self drop: self checkpointDirectory , '/' , each key ] ].
	(disk sizeOf: self basePath) ifNotNil: [ :size | self drop: self basePath ].
	baseHomes := nil.
	checkpoints := Dictionary new.
	eligibility := nil.
	committed := 0.
	base := 0.
	baseTerm := 0.
	segments := OrderedCollection new.
	locations := OrderedCollection new.
	tailSize := 0.
	used := 0.
	restoring := 2.
	^ self writeTerm: term vote: vote
]

{ #category : #faults }
TesseraFileStore >> isRestoring [
	"Whether I was rebuilt and do not hold yet what my voter once acknowledged (rebuild, endRestoring:): it neither votes nor stands for election meanwhile. It is durable with the term and the vote, from before the first file of a rebuild goes."
	^ restoring > 0
]

{ #category : #faults }
TesseraFileStore >> endRestoring: anIncarnation [
	"My voter holds its leader's log through where it ended after the rebuild (TesseraRaftNode restored:): from now on it votes again."
	self checkWriter: anIncarnation.
	restoring = 0 ifTrue: [ ^ self ].
	restoring := 0.
	self writeTerm: term vote: vote
]

{ #category : #opening }
TesseraFileStore class >> removeLeftoversIn: aDirectory of: aDisk [
	"Delete what a replace left in aDirectory of aDisk, '' for the data directory itself, where the process ended in it: the file that was to take another's place, '.<its name>.replacing-<process>-<number>'. Nobody reads one, and it may be as large as what it was to replace. For whoever alone writes there. My own directories I clear when I open (removeStrayFilesIn:)."
	(aDisk list: aDirectory) do: [ :each |
		(each value not and: [ self isLeftover: each key ]) ifTrue: [
			aDisk delete: (aDirectory isEmpty ifTrue: [ each key ] ifFalse: [ aDirectory , '/' , each key ]) ] ]
]

{ #category : #opening }
TesseraFileStore class >> isLeftover: aName [
	"Whether aName is '.<a name>.replacing-<process>-<number>', as the kernel's replace makes it and nobody else would."
	| parts end |
	parts := aName substrings: '-'.
	parts size < 3 ifTrue: [ ^ false ].
	((parts last: 2) allSatisfy: [ :each | each allSatisfy: [ :character | character isDigit ] ]) ifFalse: [ ^ false ].
	end := '.replacing-' , (parts at: parts size - 1) , '-' , parts last.
	^ (aName beginsWith: '.') and: [ (aName endsWith: end) and: [ aName size > (end size + 1) ] ]
]

{ #category : #opening }
TesseraFileStore >> removeStrayFilesIn: aDirectory [
	"Delete the files a crashed replace left in aDirectory: their names begin with a dot."
	(disk list: aDirectory) do: [ :each |
		(each value not and: [ each key beginsWith: '.' ]) ifTrue: [ disk delete: aDirectory , '/' , each key ] ]
]

{ #category : #log }
TesseraFileStore >> resetTailSize [
	"The last segment's length on the disk: where the next record goes, records at or below the base counted."
	tailSize := segments isEmpty ifTrue: [ 0 ] ifFalse: [ disk sizeOf: (segments last at: 2) ]
]

{ #category : #paths }
TesseraFileStore >> segmentPaths [
	"The paths of the log's segments, in order."
	^ (segments collect: [ :each | each at: 2 ]) asArray
]

{ #category : #initialization }
TesseraFileStore >> setNode: aNode disk: aDisk prefix: aName segmentBytes: aSize quota: aByteCount [
	node := aNode.
	disk := aDisk.
	prefix := aName.
	segmentBytes := aSize.
	quota := aByteCount.
	writer := nil.
	withheld := false.
	homes := nil.
	self open
]

{ #category : #'term and vote' }
TesseraFileStore >> setTerm: aTerm vote: aNodeOrNil by: anIncarnation [
	"Durably record the current term and the vote cast in it, before the node answers anything that depends on them (Raft)."
	self checkWriter: anIncarnation.
	^ self writeTerm: aTerm vote: aNodeOrNil
]

{ #category : #faults }
TesseraFileStore >> stopWith: aText [
	"Stop: from now on I serve nothing, and say why (§2.1)."
	fault := aText
]

{ #category : #opening }
TesseraFileStore >> takeVote: aTriple [
	term := aTriple at: 1.
	vote := aTriple at: 2.
	epoch := aTriple at: 3.
	restoring := aTriple at: 4.
	voteKnown := true
]

{ #category : #'term and vote' }
TesseraFileStore >> termAndVote [
	"{ term. vote }, as their record was verified on open and written since."
	self checkReadable.
	^ { term. vote }
]

{ #category : #opening }
TesseraFileStore >> tornAt: anOffset of: aPath last: isLast [
	"A record cut short at anOffset of aPath. At the end of the log it is an append the process did not finish, never acknowledged, and is cut away (§7.3); short anywhere else, it stops me."
	isLast ifFalse: [ ^ self stopWith: 'the record at byte ' , anOffset printString , ' of ' , aPath , ' is cut short before the end of the log: node ' , node printString , ' stops' ].
	disk truncate: aPath to: anOffset.
	anOffset = 0 ifTrue: [
		disk delete: aPath.
		segments removeLast ].
	self resetTailSize
]

{ #category : #log }
TesseraFileStore >> truncateFrom: anIndex by: anIncarnation [
	"Drop the entries from anIndex on (Raft: a follower's suffix that conflicts with its leader's log): a record of eligibility that reaches anIndex lowered first, to the entry before it (§6.4.3: it never names an index whose entry changed), then the later segments emptied, then deleted, the last first, then the segment holding anIndex cut at its record, each synced, so that a crash leaves a prefix of the log. Never at or below my base, which a checkpoint of committed entries covers."
	| from location path |
	self checkWriter: anIncarnation.
	from := anIndex max: 1.
	from <= base ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' keeps its entries through its base ' , base printString ].
	from > self lastIndex ifTrue: [ ^ self lastIndex ].
	(eligibility notNil and: [ (eligibility at: 1) >= from ]) ifTrue: [
		self writeEligibility: { from - 1. self termAt: from - 1. eligibility at: 3. eligibility at: 4 } ].
	location := locations at: from - base.
	path := location at: 1.
	[ (segments last at: 2) = path ] whileFalse: [ self drop: (segments removeLast at: 2) ].
	(location at: 2) = 0
		ifTrue: [ self drop: (segments removeLast at: 2) ]
		ifFalse: [ disk truncate: path to: (location at: 2) ].
	[ self lastIndex >= from ] whileTrue: [ used := used - locations removeLast last ].
	self resetTailSize.
	^ self lastIndex
]

{ #category : #accessing }
TesseraFileStore >> used [
	^ used
]

{ #category : #opening }
TesseraFileStore >> vote: aTriple equals: anotherTriple [
	^ (1 to: 4) allSatisfy: [ :i | (aTriple at: i) = (anotherTriple at: i) ]
]

{ #category : #paths }
TesseraFileStore >> votePaths [
	^ { prefix , '/vote-1'. prefix , '/vote-2' }
]

{ #category : #'term and vote' }
TesseraFileStore >> writeTerm: aTerm vote: aVote [
	"Replace both copies of the record, the first before the second, each atomically; a failure stops me."
	| record var done |
	record := self class recordOf: (self class bodyOfTerm: aTerm vote: aVote epoch: epoch restoring: restoring).
	done := false.
	[ disk replace: self votePaths first bytes: record.
	disk replace: self votePaths last bytes: record.
	done := true ] ensure: [ done ifFalse: [ self stopWith: 'writing the term and vote of node ' , node printString , ' failed: it stops' ] ].
	term := aTerm.
	vote := aVote.
	voteKnown := true.
	^ aTerm
]

{ #category : #log }
TesseraFileStore >> append: anEntry by: anIncarnation [
	"Acknowledge anEntry, the next one, durably, accepted in its own term (a leader's entry, or a journal's): append:acceptedIn:by:."
	^ self append: anEntry acceptedIn: anEntry term by: anIncarnation
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointBytes [
	"The content of the copy of my group's one home (checkpointBytesOf:), verified as it is read; nil when I hold none, or when it fails its checksum now."
	^ self soleHome ifNil: [ nil ] ifNotNil: [ :home | self checkpointBytesOf: home ]
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointManifest [
	"{ home. cut. C } of the copy of my group's one home (checkpointManifestOf:); nil when I hold none."
	^ self soleHome ifNil: [ nil ] ifNotNil: [ :home | self checkpointManifestOf: home ]
]

{ #category : #checkpoints }
TesseraFileStore >> putCheckpoint: someBytes home: aHome cut: anIndex by: anIncarnation [
	"Keep aHome's checkpoint content as of cut anIndex in place of that home's copy before it — its file replaced atomically, then read back and verified (writeCheckpoint:home:cut:sum:) — and answer its manifest { home. cut. C }. Refused before effect while checkpoint storage is withheld (§7.3) or when the quota cannot hold it with my entries and the other homes' copies (§2.4); a copy no later than the one held of the home changes nothing."
	| held |
	self checkWriter: anIncarnation.
	withheld ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no checkpoint storage' ].
	held := checkpoints at: aHome ifAbsent: [ nil ].
	(held notNil and: [ (held at: 2) >= anIndex ]) ifTrue: [ ^ self checkpointManifestOf: aHome ].
	used + (self checkpointSizeBesides: { aHome }) + someBytes size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	^ self writeCheckpoint: someBytes home: aHome cut: anIndex sum: ((TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16)
]

{ #category : #faults }
TesseraFileStore >> withholdCheckpoints: aBoolean [
	"Take checkpoint storage away (aBoolean true), or give it back: §7.3's 'Checkpoints withheld'."
	withheld := aBoolean
]

{ #category : #records }
TesseraFileStore class >> bodyOfBase: anIndex term: aTerm replacing: aBoolean homes: someHomes [
	"The canonical encoding of the base record: the index the log begins after and its entry's term; whether the segments on the disk are still those of the log that a leader's checkpoint replaces (installSnapshot:cut:term:by:); and the homes whose checkpoints stand in for what the log no longer holds, ascending; without them (nil) the record of a version before TM9, as it was read."
	someHomes isNil ifTrue: [ ^ TesseraTce encode: (aBoolean ifTrue: [ { anIndex. aTerm. true } ] ifFalse: [ { anIndex. aTerm } ]) ].
	^ TesseraTce encode: { anIndex. aTerm. aBoolean. someHomes asArray }
]

{ #category : #records }
TesseraFileStore class >> baseOfRecord: aRecord [
	"{ base. baseTerm. replacing. homes } that a whole base record holds, verified, homes nil in one of a version before TM9, which had two fields, or a third, true, while it was replacing; nil when anything fails."
	| body fields |
	body := self bodyOfRecord: aRecord.
	body isNil ifTrue: [ ^ nil ].
	fields := [ TesseraTce decode: body ] on: Error do: [ :e | e return: nil ].
	((fields isKindOf: Array) and: [ (fields size between: 2 and: 4) and: [ (fields copyFrom: 1 to: 2) allSatisfy: [ :each | each isInteger and: [ each >= 0 ] ] ] ]) ifFalse: [ ^ nil ].
	fields size = 4 ifTrue: [
		(((fields at: 3) == true or: [ (fields at: 3) == false ]) and: [ ((fields at: 4) isKindOf: Array) and: [ (fields at: 4) allSatisfy: [ :each | each isInteger ] ] ]) ifFalse: [ ^ nil ].
		^ fields ].
	(fields size = 2 or: [ (fields at: 3) == true ]) ifFalse: [ ^ nil ].
	^ { fields first. fields at: 2. fields size = 3. nil }
]

{ #category : #paths }
TesseraFileStore >> basePath [
	^ prefix , '/base'
]

{ #category : #log }
TesseraFileStore >> base [
	"The index my log begins after: the entries through it were dropped with a compacted prefix (0 when none was)."
	^ base
]

{ #category : #log }
TesseraFileStore >> termAt: anIndex [
	"The term of the entry at anIndex: at my base the base's term (0 at index 0 of an uncompacted log), after it the entry's own, verified; below it the entry is gone (TesseraLogCompacted)."
	self checkReadable.
	anIndex = base ifTrue: [ ^ baseTerm ].
	^ (self entryAt: anIndex) term
]

{ #category : #log }
TesseraFileStore >> writeBase: anIndex term: aTerm [
	^ self writeBase: anIndex term: aTerm replacing: false
]

{ #category : #log }
TesseraFileStore >> writeBase: anIndex term: aTerm replacing: aBoolean [
	"Replace the file base atomically with { anIndex. aTerm. aBoolean. baseHomes }, before any segment it lets go is deleted; a failure stops me, since which prefix the disk holds is then unknown."
	| var done |
	done := false.
	[ disk replace: self basePath bytes: (self class recordOf: (self class bodyOfBase: anIndex term: aTerm replacing: aBoolean homes: baseHomes)).
	done := true ] ensure: [ done ifFalse: [ self stopWith: 'writing the base of node ' , node printString , ' failed: it stops' ] ].
	^ anIndex
]

{ #category : #log }
TesseraFileStore >> dropCompactedSegments [
	"Delete the segments that hold nothing after the base: every one followed by a segment that begins at or below the base + 1. The last, where appends go, stays."
	[ segments size > 1 and: [ (segments at: 2) first <= (base + 1) ] ] whileTrue: [ self drop: (segments removeFirst at: 2) ]
]

{ #category : #opening }
TesseraFileStore >> openBase [
	"The log's base and its entry's term, from the file base: 0 and 0 without one; a record that fails stops me, since which prefix is gone is then unknown."
	| size pair |
	size := disk sizeOf: self basePath.
	size isNil ifTrue: [ ^ self ].
	pair := self class baseOfRecord: (self readWhole: self basePath size: size).
	pair isNil ifTrue: [ ^ self stopWith: 'the base of node ' , node printString , ' fails its checksum: it stops' ].
	base := pair first.
	baseTerm := pair at: 2.
	baseHomes := pair at: 4.
	(pair at: 3) ifTrue: [ self finishReplacing ]
]

{ #category : #opening }
TesseraFileStore >> finishReplacing [
	"The process ended while a leader's checkpoint took the place of my log (installSnapshot:cut:term:by:): the checkpoint is here and the base names its cut, so what the segments hold goes, all of it, as it would have gone then, and the record of eligibility says no more than the base."
	(disk list: self logDirectory) do: [ :each | each value ifFalse: [ self drop: self logDirectory , '/' , each key ] ].
	(disk sizeOf: self eligibilityPath) ifNotNil: [ :size |
		(self class eligibilityOfRecord: (self readWhole: self eligibilityPath size: size)) ifNotNil: [ :held |
			((held at: 1) >= base or: [ (held at: 5) > base ]) ifTrue: [
				committed := base.
				self writeEligibility: { base. baseTerm. held at: 3. held at: 4 } ] ] ].
	self writeBase: base term: baseTerm
]

{ #category : #opening }
TesseraFileStore >> openSegment: aName last: isLast after: anIndex [
	"Read and verify every record of the segment aName (§7.3): its first entry follows entry anIndex, or, for the first segment kept (anIndex 0), lies at the base + 1 or before it; records at or below the base are verified, and not served. Answers the index of the last record read."
	| path size first bytes var offset var index |
	path := self logDirectory , '/' , aName.
	size := disk sizeOf: path.
	size isNil ifTrue: [
		self stopWith: 'segment ' , aName , ' of node ' , node printString , ' went as it was read: it stops'.
		^ anIndex ].
	first := aName asInteger.
	(anIndex = 0 ifTrue: [ first <= (base + 1) ] ifFalse: [ first = (anIndex + 1) ]) ifFalse: [
		self stopWith: 'segment ' , aName , ' of node ' , node printString , ' does not continue its log at entry ' , ((anIndex max: base) + 1) printString , ': it stops'.
		^ anIndex ].
	segments add: { first. path }.
	bytes := self readWhole: path size: size.
	offset := 0.
	index := first - 1.
	[ offset < bytes size ] whileTrue: [ | length end entry |
		bytes size - offset < 12 ifTrue: [
			self tornAt: offset of: path last: isLast.
			^ index ].
		length := self class lengthOf: (bytes copyFrom: offset + 1 to: offset + 12).
		length isNil ifTrue: [
			self stopWith: 'the record at byte ' , offset printString , ' of ' , path , ' has a damaged header: node ' , node printString , ' stops'.
			^ index ].
		end := offset + length + self class overhead.
		end > bytes size ifTrue: [
			self tornAt: offset of: path last: isLast.
			^ index ].
		entry := self class entryOfRecord: (bytes copyFrom: offset + 1 to: end).
		entry isNil ifTrue: [
			self stopWith: 'the record at byte ' , offset printString , ' of ' , path , ' fails its checksum: node ' , node printString , ' stops'.
			^ index ].
		entry index = (index + 1) ifFalse: [
			self stopWith: 'the record at byte ' , offset printString , ' of ' , path , ' holds entry ' , entry index printString , ' where entry ' , (index + 1) printString , ' belongs: node ' , node printString , ' stops'.
			^ index ].
		index := entry index.
		index > base ifTrue: [
			locations add: { path. offset. end - offset. entry home. entry payload size }.
			used := used + entry payload size ].
		offset := end ].
	tailSize := offset.
	^ index
]

{ #category : #checkpoints }
TesseraFileStore >> writeCheckpoint: someBytes home: aHome cut: anIndex sum: aSum [
	"Replace aHome's checkpoint file atomically with a record of { aHome. anIndex. aSum. someBytes } (its checksum covering every field), read it back and verify it; the home's manifest is then { aHome. anIndex. aSum }, which I answer. One that does not read back is refused (TesseraStoreRefused), and I then hold none of the home."
	| path held |
	path := self checkpointPathOf: aHome.
	disk replace: path bytes: (self class recordOf: (TesseraTce encode: { aHome. anIndex. aSum. someBytes })).
	held := self readCheckpointAt: path.
	(held notNil and: [ (held at: 2) = anIndex and: [ (held at: 3) = aSum ] ]) ifFalse: [
		checkpoints removeKey: aHome ifAbsent: [ nil ].
		^ TesseraStoreRefused new signal: 'node ' , node printString , ' could not read back its checkpoint of home ' , aHome printString ].
	checkpoints at: aHome put: { aHome. anIndex. aSum. someBytes size } asReadOnlyCopy.
	^ self checkpointManifestOf: aHome
]

{ #category : #checkpoints }
TesseraFileStore >> compactThrough: aCut by: anIncarnation [
	"Drop the entries through aCut, a qualifying checkpoint's cut (§2.4, §5.1), when the copy of every home of my group covers it — each one's cut at aCut or later, its content read back and verified now (coveredCut) — and never further (L1015), so that the group's log keeps whatever one of its homes still needs: the base and its entry's term written first, then the segments wholly at or below it deleted, so that a crash between the two leaves segments open deletes. The bytes the entries took are free again (L2562). A cut I cannot drop through changes nothing. Answers my base."
	| covered |
	self checkWriter: anIncarnation.
	(aCut > base and: [ aCut <= self lastIndex ]) ifFalse: [ ^ base ].
	covered := self coveredCut.
	(covered notNil and: [ covered >= aCut ]) ifFalse: [ ^ base ].
	^ self dropThrough: aCut
]

{ #category : #checkpoints }
TesseraFileStore >> dropThrough: aCut [
	"Drop the entries through aCut, which every home's copy was found to cover just now."
	| cutTerm |
	(aCut > base and: [ aCut <= self lastIndex ]) ifFalse: [ ^ base ].
	cutTerm := (self entryAt: aCut) term.
	baseHomes := self checkpointHomes.
	self writeBase: aCut term: cutTerm.
	[ base < aCut ] whileTrue: [
		used := used - locations removeFirst last.
		base := base + 1 ].
	baseTerm := cutTerm.
	self dropCompactedSegments.
	^ base
]

{ #category : #checkpoints }
TesseraFileStore >> installSnapshot: someBytes home: aHome cut: aCut term: aTerm sum: aSum by: anIncarnation [
	"A leader's checkpoint of aHome as of cut aCut in place of the entries I lack (installSnapshot:cut:term:by: with that one copy): answers the copy's manifest { home. cut. C }."
	^ (self installSnapshot: { { aHome. aCut. aSum. someBytes } } cut: aCut term: aTerm by: anIncarnation) first
]

{ #category : #accessing }
TesseraFileStore >> quota [
	"The bytes of payload I may hold, entries and checkpoint copy together (§2.4; Appendix A's Q, scaled): past it a write is refused before effect."
	^ quota
]

{ #category : #records }
TesseraFileStore class >> bodyOf: anEntry acceptedIn: aTerm [
	"The canonical encoding (TCE-1) of anEntry's seven fields (TesseraLogEntry fields), its checksum among them, followed by aTerm, the term of the leader from which the voter accepted it (§6.4.3 'Across a restart'; TM4's slice 4f2)."
	^ TesseraTce encode: anEntry fields , { aTerm }
]

{ #category : #records }
TesseraFileStore class >> acceptedEntryOfRecord: aRecord [
	"{ entry. acceptedTerm } that a whole log record holds, verified: the record's checksum, then the entry's own (TesseraLogEntry fromFields:), and a term of acceptance no earlier than the entry's; nil when anything fails, a record of slice 3b's seven fields alone among them."
	| body fields entry |
	body := self bodyOfRecord: aRecord.
	body isNil ifTrue: [ ^ nil ].
	fields := [ TesseraTce decode: body ] on: Error do: [ :e | e return: nil ].
	((fields isKindOf: Array) and: [ fields size = 8 and: [ fields last isInteger ] ]) ifFalse: [ ^ nil ].
	entry := TesseraLogEntry fromFields: (fields copyFrom: 1 to: 7).
	(entry notNil and: [ fields last >= entry term ]) ifFalse: [ ^ nil ].
	^ { entry. fields last }
]

{ #category : #records }
TesseraFileStore class >> bodyOfEligibility: aRecord committed: anIndex [
	"The canonical encoding of the record of eligibility { logIndex. logTerm. term. vote }, a vote that is a Symbol (#abstain) by its UTF-8 bytes, followed by anIndex, the commit position kept with it (commitPosition; TM9's slice 9a1), where there is one: the journals of the identity authority and of a machine's trust, which use the record to know a log that lost its end, name none, and stay as they were."
	| voted |
	voted := aRecord at: 4.
	^ TesseraTce encode: { aRecord at: 1. aRecord at: 2. aRecord at: 3. (voted isSymbol ifTrue: [ voted asString utf8Encoded ] ifFalse: [ voted ]) } , (anIndex = 0 ifTrue: [ #() asArray ] ifFalse: [ { anIndex } ])
]

{ #category : #records }
TesseraFileStore class >> eligibilityOfRecord: aRecord [
	"{ logIndex. logTerm. term. vote. commit position } that a whole record of eligibility holds, verified; nil when anything fails. A record of four elements names no commit position: 0, which says nothing. One written before TM9's slice 9a1 has four, and so has one of a journal that is no voter's."
	| body read fields |
	body := self bodyOfRecord: aRecord.
	body isNil ifTrue: [ ^ nil ].
	read := [ TesseraTce decode: body ] on: Error do: [ :e | e return: nil ].
	((read isKindOf: Array) and: [ read size = 4 or: [ read size = 5 ] ]) ifFalse: [ ^ nil ].
	fields := read size = 4 ifTrue: [ read , { 0 } ] ifFalse: [ read ].
	({ fields at: 1. fields at: 2. fields at: 3. fields at: 5 } allSatisfy: [ :each | each isInteger and: [ each >= 0 ] ]) ifFalse: [ ^ nil ].
	^ { fields at: 1. fields at: 2. fields at: 3. ((fields at: 4) = 'abstain' utf8Encoded ifTrue: [ #abstain ] ifFalse: [ fields at: 4 ]). fields at: 5 } asReadOnlyCopy
]

{ #category : #log }
TesseraFileStore >> append: anEntry acceptedIn: aTerm by: anIncarnation [
	"Acknowledge anEntry, the next one, durably, with aTerm, the term of the leader from which the voter accepted it (§6.4.3 'Across a restart'): its record appended and synced before I answer. Refused before effect past the quota (§2.4), for an entry that fails its own checksum, which would stop me when read, and for a term of acceptance earlier than the entry's; a failed or unexpected write stops me, since the file's end is then unknown."
	| record path var done var answered |
	self checkWriter: anIncarnation.
	anEntry index = (self lastIndex + 1) ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' is not the next one' ].
	aTerm < anEntry term ifTrue: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' of term ' , anEntry term printString , ' cannot be accepted in the earlier term ' , aTerm printString ].
	used + anEntry payload size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	anEntry isIntact ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' fails its checksum and is not stored' ].
	record := self class recordOf: (self class bodyOf: anEntry acceptedIn: aTerm).
	(segments isEmpty or: [ tailSize > 0 and: [ tailSize + record size > segmentBytes ] ]) ifTrue: [
		segments add: { anEntry index. self logDirectory , '/' , (self class segmentNameOf: anEntry index) }.
		tailSize := 0 ].
	path := segments last at: 2.
	done := false.
	answered := nil.
	[ answered := disk append: path bytes: record sync: true.
	done := true ] ensure: [ done ifFalse: [ self stopWith: 'appending entry ' , anEntry index printString , ' to node ' , node printString , ' failed: it stops' ] ].
	answered = (tailSize + record size) ifFalse: [
		self stopWith: 'segment ' , path , ' of node ' , node printString , ' is not as long as its records: it stops'.
		^ self checkReadable ].
	locations add: { path. tailSize. record size. anEntry home. anEntry payload size }.
	tailSize := answered.
	used := used + anEntry payload size.
	^ anEntry index
]

{ #category : #log }
TesseraFileStore >> acceptedTermAt: anIndex [
	"The term of the leader from which the voter accepted the entry at anIndex (§6.4.3), read and verified with its entry; an entry at or below my base is gone (TesseraLogCompacted)."
	^ (self acceptedEntryAt: anIndex) last
]

{ #category : #log }
TesseraFileStore >> acceptedEntryAt: anIndex [
	"{ entry. acceptedTerm } of the record at anIndex, read and verified (§2.1): one that fails stops me; one at or below my base was dropped with the prefix (TesseraLogCompacted)."
	| location pair |
	self checkReadable.
	anIndex <= base ifTrue: [ ^ TesseraLogCompacted new signal: 'entry ' , anIndex printString , ' of node ' , node printString , ' is compacted: its log begins after ' , base printString ].
	location := locations at: anIndex - base.
	pair := self class acceptedEntryOfRecord: (disk read: (location at: 1) from: (location at: 2) count: (location at: 3)).
	(pair notNil and: [ pair first index = anIndex ]) ifFalse: [
		self stopWith: 'entry ' , anIndex printString , ' of node ' , node printString , ' fails its checksum: the node stops'.
		^ self checkReadable ].
	^ pair
]

{ #category : #paths }
TesseraFileStore >> eligibilityPath [
	^ prefix , '/eligible'
]

{ #category : #opening }
TesseraFileStore >> openEligibility [
	"The record of eligibility, from the file eligible: none without the file; one that fails, or that names an entry my log does not hold in that term, stops me (§2.1), since what is eligible is then unknown. One that names an entry before my base, or at it in another term, was written before a leader's checkpoint took those entries' place, and the process ended in between: what a checkpoint covers was committed, so my log is eligible through the base, and the term and the vote as recorded. One beyond my last entry says that I acknowledged more than I hold, a segment lost, empty or cut among the reasons."
	| size held |
	eligibility := nil.
	size := disk sizeOf: self eligibilityPath.
	size isNil ifTrue: [ ^ self ].
	held := self class eligibilityOfRecord: (self readWhole: self eligibilityPath size: size).
	held isNil ifTrue: [ ^ self stopWith: 'the record of eligibility of node ' , node printString , ' fails its checksum: it stops' ].
	(held at: 5) <= self lastIndex ifFalse: [ ^ self stopWith: 'the record of eligibility of node ' , node printString , ' says that entry ' , (held at: 5) printString , ' was committed, which its log does not hold: it stops' ].
	committed := held at: 5.
	((held at: 1) < base or: [ (held at: 1) = base and: [ (held at: 2) ~= baseTerm ] ]) ifTrue: [
		committed := committed max: base.
		^ self writeEligibility: { base. baseTerm. held at: 3. held at: 4 } ].
	((held at: 1) between: base and: self lastIndex) ifFalse: [ ^ self stopWith: 'the record of eligibility of node ' , node printString , ' names entry ' , (held at: 1) printString , ', which its log does not hold: it stops' ].
	(self termAt: (held at: 1)) = (held at: 2) ifFalse: [ ^ self stopWith: 'the record of eligibility of node ' , node printString , ' names entry ' , (held at: 1) printString , ' in another term: it stops' ].
	eligibility := (held copyFrom: 1 to: 4) asReadOnlyCopy
]

{ #category : #eligibility }
TesseraFileStore >> recordEligibility: aRecord by: anIncarnation [
	"recordEligibility:committed:by:, the commit position as I hold it."
	^ self recordEligibility: aRecord committed: committed by: anIncarnation
]

{ #category : #eligibility }
TesseraFileStore >> commitPosition [
	"How far my log is known to be committed, as far as my voter recorded it in the file eligible (recordEligibility:committed:by:), and at least through my base, since a checkpoint covers committed entries alone. One voter's durable commit position shows that the entries it covers were committed (§6.4.4, 'Shown committed, by state made from it'), also where the other voters' state is lost. A store that has stopped answers nothing."
	self checkReadable.
	^ committed max: base
]

{ #category : #eligibility }
TesseraFileStore >> recordEligibility: aRecord committed: anIndex by: anIncarnation [
	"Durably record aRecord { logIndex. logTerm. term. vote } in the file eligible, replaced atomically: the voter's log is eligible through logIndex, whose entry has logTerm, and the term and vote are those eligible (§6.4.3 'Across a restart'); and, in the same write, that my log is committed through anIndex, as the voter knows it then (commitPosition; TM9's slice 9a1). The voter calls it only after the validation it records has succeeded ('The record follows the validation'). Refused for an index my log does not hold, a log term that is not its entry's, or a commit position past my log."
	self checkWriter: anIncarnation.
	anIndex <= self lastIndex ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds no committed entry ' , anIndex printString ].
	((aRecord at: 1) between: base and: self lastIndex) ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds no entry ' , (aRecord at: 1) printString ].
	(self termAt: (aRecord at: 1)) = (aRecord at: 2) ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , (aRecord at: 1) printString , ' of node ' , node printString , ' is not of term ' , (aRecord at: 2) printString ].
	committed := committed max: anIndex.
	^ self writeEligibility: aRecord
]

{ #category : #eligibility }
TesseraFileStore >> writeEligibility: aRecord [
	"Replace the file eligible atomically with aRecord and the commit position I hold; a failure stops me, since what the disk records is then unknown."
	| var done |
	done := false.
	[ disk replace: self eligibilityPath bytes: (self class recordOf: (self class bodyOfEligibility: aRecord committed: committed)).
	done := true ] ensure: [ done ifFalse: [ self stopWith: 'writing the record of eligibility of node ' , node printString , ' failed: it stops' ] ].
	eligibility := aRecord asArray asReadOnlyCopy.
	^ eligibility
]

{ #category : #eligibility }
TesseraFileStore >> eligibility [
	"The record of eligibility { logIndex. logTerm. term. vote } as the file eligible holds it, verified on open, or nil when none was recorded."
	self checkReadable.
	^ eligibility
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointBytesOf: aHome [
	"The content of aHome's copy, verified as it is read; nil when I hold none or it fails its checksum now. A copy that fails while my log begins after a base stops me (TesseraLogFault): the prefix is gone, and nothing stands in for it (L1015)."
	| copy held |
	copy := checkpoints at: aHome ifAbsent: [ ^ nil ].
	held := self readCheckpointAt: (self checkpointPathOf: aHome).
	(held notNil and: [ held first = aHome and: [ (held at: 2) = (copy at: 2) ] ]) ifTrue: [ ^ held at: 4 ].
	base > 0 ifTrue: [
		self stopWith: 'the checkpoint of node ' , node printString , ' for home ' , aHome printString , ' fails its checksum where its log begins after ' , base printString , ': it stops'.
		^ self checkReadable ].
	^ nil
]

{ #category : #paths }
TesseraFileStore >> checkpointDirectory [
	^ prefix , '/checkpoints'
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointHomes [
	"The homes whose copies I hold, in ascending order."
	^ (checkpoints keys asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointManifestOf: aHome [
	"{ home. cut. C } of aHome's copy, as verified when it was written or opened; nil when I hold none."
	^ ((checkpoints at: aHome ifAbsent: [ ^ nil ]) copyFrom: 1 to: 3) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointManifests [
	"{ home. cut. C } of every copy I hold, in ascending order of home: what an answer to an append carries (TesseraRaftNode heldCopies), so asked at every heartbeat: none at once when I hold none."
	checkpoints isEmpty ifTrue: [ ^ #() ].
	^ (self checkpointHomes collect: [ :home | self checkpointManifestOf: home ]) asArray asReadOnlyCopy
]

{ #category : #paths }
TesseraFileStore >> checkpointNameOf: aHome [
	"The name of aHome's checkpoint file: its canonical encoding (TCE-1) in hex, so that every home has a name of its own and a name tells its home."
	^ TesseraTce hexOf: (TesseraTce encode: aHome)
]

{ #category : #paths }
TesseraFileStore >> checkpointPathOf: aHome [
	^ self checkpointDirectory , '/' , (self checkpointNameOf: aHome)
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointSizeBesides: someHomes [
	"The bytes of the copies I hold of the homes not in someHomes."
	^ checkpoints values inject: 0 into: [ :sum :copy | (someHomes includes: copy first) ifTrue: [ sum ] ifFalse: [ sum + copy last ] ]
]

{ #category : #checkpoints }
TesseraFileStore >> coveredCut [
	"The cut through which every home of my group has a copy that verifies now (checkpointBytesOf:) — the least of their cuts —, or nil when one of them has none (or I know no home): no compaction may pass it (L1015)."
	| known |
	known := self homes.
	known isEmpty ifTrue: [ ^ nil ].
	^ known inject: nil into: [ :least :home | | copy |
		copy := checkpoints at: home ifAbsent: [ ^ nil ].
		(self checkpointBytesOf: home) isNil ifTrue: [ ^ nil ].
		least isNil ifTrue: [ copy at: 2 ] ifFalse: [ least min: (copy at: 2) ] ]
]

{ #category : #checkpoints }
TesseraFileStore >> homes [
	"The homes of my group as far as I know, in ascending order: those that I was told (homes:), those whose copies I hold, and those of which my log has an entry. My log may tell me of a home before the node does: where a home is added and the nodes are started again one after the other, the last one runs without it for a while. What it let go of that home's would be missed later, when it is told, so that no compaction passes a home that is here and has no copy."
	| found |
	found := self homesOfEntriesThrough: self lastIndex.
	found addAll: checkpoints keys.
	homes ifNotNil: [ found addAll: homes ].
	^ (found asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraFileStore >> homesOfEntriesThrough: anIndex [
	"The homes with an entry in my log at or below anIndex, a Set."
	| found |
	found := Set new.
	1 to: (anIndex - base min: locations size) do: [ :i | found add: ((locations at: i) at: 4) ].
	^ found
]

{ #category : #checkpoints }
TesseraFileStore >> homes: aCollection [
	"The homes of my group (TM5's slice 5a1), told by the node, again when one is created: a compaction keeps whatever one of them still needs, and a home without a verified copy holds my base where it is. Where a version before TM9 wrote my base record, which names no homes, and I hold a copy of every one that I know of (homes), the record names them from now on: a home that is added later is then known to be new (startOf:)."
	homes := (aCollection asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy.
	(fault isNil and: [ base > 0 and: [ baseHomes isNil and: [ homes notEmpty and: [ self homes allSatisfy: [ :each | checkpoints includesKey: each ] ] ] ] ]) ifFalse: [ ^ homes ].
	baseHomes := self checkpointHomes.
	self writeBase: base term: baseTerm.
	^ homes
]

{ #category : #checkpoints }
TesseraFileStore >> installSnapshot: someCopies cut: aCut term: aTerm by: anIncarnation [
	"Take a leader's checkpoints in place of the entries I lack (Raft's InstallSnapshot; TM4's slice 4b2, a copy per home since TM5's slice 5a1), as TesseraMemoryStore does: someCopies, each { home. cut. C. content } with its cut at aCut or later, every content checked against its C before anything changes; then each copy written, read back and verified, then the base, then — when my log holds the cut's entry in aTerm — the entries through the cut dropped with the segments wholly at or below it, and otherwise the record of eligibility set to the cut where it named an entry of the old log there or after it, then every segment. A home the leader sent none of keeps a copy that covers aCut. Refused before effect while checkpoint storage is withheld (§7.3), for content that fails its C, for a copy before aCut, for a cut at or below my base, past the quota (§2.4), and where I hold a copy of a home that covers less than aCut and the leader sent none of it: a home created since the leader's base has no such copy anywhere, so the leader has lost one, and what I hold of that home must not go with it. Answers the manifests { home. cut. C } of the copies taken, in their order."
	| keep kept sent size |
	self checkWriter: anIncarnation.
	withheld ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no checkpoint storage' ].
	someCopies do: [ :copy |
		((TesseraSha384 digestOf: copy last) copyFrom: 1 to: 16) = (copy at: 3) ifFalse: [ ^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' fails its checksum' ].
		(copy at: 2) < aCut ifTrue: [ ^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' holds a copy before its cut' ] ].
	aCut <= base ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds its log through ' , base printString , ' already' ].
	keep := aCut <= self lastIndex and: [ (self entryAt: aCut) term = aTerm ].
	kept := keep
		ifTrue: [ ((aCut + 1 - base) to: locations size) inject: 0 into: [ :sum :i | sum + (locations at: i) last ] ]
		ifFalse: [ 0 ].
	sent := (someCopies collect: [ :copy | copy first ]) asArray.
	checkpoints values do: [ :copy |
		((copy at: 2) < aCut and: [ (sent includes: copy first) not ]) ifTrue: [
			^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' lacks home ' , copy first printString , ', of which it holds a checkpoint' ] ].
	((self homesOfEntriesThrough: (keep ifTrue: [ aCut ] ifFalse: [ aCut min: committed ])) reject: [ :home | (sent includes: home) or: [ checkpoints includesKey: home ] ]) do: [ :home |
		^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' lacks home ' , home printString , ', of which it holds committed entries' ].
	size := (self checkpointSizeBesides: sent) + (someCopies inject: 0 into: [ :sum :copy | sum + copy last size ]).
	kept + size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	someCopies do: [ :copy | self writeCheckpoint: copy last home: copy first cut: (copy at: 2) sum: (copy at: 3) ].
	baseHomes := self checkpointHomes.
	self writeBase: aCut term: aTerm replacing: keep not.
	keep
		ifTrue: [
			[ base < aCut ] whileTrue: [
				locations removeFirst.
				base := base + 1 ].
			self dropCompactedSegments ]
		ifFalse: [
			(eligibility notNil and: [ (eligibility at: 1) >= aCut or: [ committed > aCut ] ]) ifTrue: [
				committed := aCut.
				self writeEligibility: { aCut. aTerm. eligibility at: 3. eligibility at: 4 } ].
			segments do: [ :each | self drop: (each at: 2) ].
			self writeBase: aCut term: aTerm.
			segments := OrderedCollection new.
			locations := OrderedCollection new.
			tailSize := 0.
			base := aCut ].
	baseTerm := aTerm.
	used := kept.
	^ (someCopies collect: [ :copy | self checkpointManifestOf: copy first ]) asArray asReadOnlyCopy
]

{ #category : #opening }
TesseraFileStore >> openCheckpoints [
	"Read every file of my checkpoint directory, each verified (readCheckpointAt:): a copy whose record verifies and whose file is named for its home is held, { home. cut. C. size }; a damaged one is held as none, and stops me where my log begins after a base (L1015), unless I have stopped already. The files a crashed replace left are deleted first."
	| var damaged |
	damaged := false.
	self removeStrayFilesIn: self checkpointDirectory.
	(disk list: self checkpointDirectory) do: [ :each |
		each value ifFalse: [ | held |
			held := self readCheckpointAt: self checkpointDirectory , '/' , each key.
			(held notNil and: [ (self checkpointNameOf: held first) = each key ])
				ifTrue: [ checkpoints at: held first put: { held first. held at: 2. held at: 3. (held at: 4) size } asReadOnlyCopy ]
				ifFalse: [ damaged := true ] ] ].
	(damaged and: [ fault isNil and: [ base > 0 ] ]) ifTrue: [
		self stopWith: 'a checkpoint of node ' , node printString , ' fails its checksum where its log begins after ' , base printString , ': it stops' ]
]

{ #category : #checkpoints }
TesseraFileStore >> readCheckpointAt: aPath [
	"{ home. cut. C. content } of the checkpoint file at aPath, verified: a record whose checksum covers every field, and whose content matches C; nil when there is none, or when the record fails, does not decode, or its content fails C."
	| size body fields |
	size := disk sizeOf: aPath.
	size isNil ifTrue: [ ^ nil ].
	body := self class bodyOfRecord: (self readWhole: aPath size: size).
	body isNil ifTrue: [ ^ nil ].
	fields := [ TesseraTce decode: body ] on: Error do: [ :e | e return: nil ].
	((fields isKindOf: Array) and: [ fields size = 4 and: [ (fields at: 2) isInteger and: [ (fields at: 4) isKindOf: ByteArray ] ] ]) ifFalse: [ ^ nil ].
	((TesseraSha384 digestOf: (fields at: 4)) copyFrom: 1 to: 16) = (fields at: 3) ifFalse: [ ^ nil ].
	^ fields
]

{ #category : #checkpoints }
TesseraFileStore >> snapshotCopies [
	"{ home. cut. C. content } of every copy I hold that verifies now, in ascending order of home: what InstallSnapshot carries."
	| found |
	found := OrderedCollection new.
	self checkpointHomes do: [ :home |
		(self checkpointBytesOf: home) ifNotNil: [ :bytes | | copy |
			copy := checkpoints at: home.
			found add: { home. copy at: 2. copy at: 3. bytes } asReadOnlyCopy ] ].
	^ found asArray asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraFileStore >> snapshotCut [
	"Where a snapshot of my copies can make a follower's log begin (TesseraRaftNode sendSnapshotTo:into:): the least, over the homes of my group, of the cut of the home's copy, or of my base for a home of which I hold none — a home created after my base has all its entries after it. Never below my base: what lies at or below it is in the copies."
	^ self homes inject: nil into: [ :least :home | | cut |
		cut := (checkpoints at: home ifAbsent: [ nil ]) ifNil: [ base ] ifNotNil: [ :copy | copy at: 2 ].
		least isNil ifTrue: [ cut ] ifFalse: [ least min: cut ] ]
]

{ #category : #checkpoints }
TesseraFileStore >> soleHome [
	"My group's one home, or nil when I know none; a store whose group has several homes is asked by home."
	| known |
	known := self homes.
	known isEmpty ifTrue: [ ^ nil ].
	known size = 1 ifFalse: [ ^ self error: 'node ' , node printString , ' holds the copies of several homes: the home must be named' ].
	^ known first
]

{ #category : #checkpoints }
TesseraFileStore >> compactThrough: aCut home: aHome by: anIncarnation [
	"Drop the entries through aCut, the cut of aHome's qualifying checkpoint (its inclusion record's, §1.5, §5.1), when my verified copy of aHome covers it, and only as far as the copy of every home of my group covers (coveredCut): through the least of aCut and the other homes' cuts, nothing while one home has no copy, so that the group's log keeps whatever one of its homes still needs (L1015; TM5's slice 5a2), as TesseraMemoryStore does. With one home this is compactThrough:by:. Answers my base."
	| own covered |
	self checkWriter: anIncarnation.
	own := self checkpointManifestOf: aHome.
	(own notNil and: [ (own at: 2) >= aCut ]) ifFalse: [ ^ base ].
	covered := self coveredCut.
	covered isNil ifTrue: [ ^ base ].
	^ self dropThrough: (aCut min: covered)
]

{ #category : #checkpoints }
TesseraFileStore >> copySizes [
	"{ home. cut. size } of every copy I hold: what the copies take of my quota (TesseraStorageAccount, TM6's slice 6i2), asked at every proposal, so without reading a file."
	^ (checkpoints values collect: [ :each | { each first. each at: 2. each last } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #accessing }
TesseraFileStore >> baseHomes [
	"The homes whose checkpoints stand in for what my log no longer holds, as the base record names them; nil without a base, and where a version before TM9 wrote it."
	^ baseHomes
]

{ #category : #checkpoints }
TesseraFileStore >> startOf: aHome [
	"The index after which every entry of aHome lies in my log although I hold no copy of the home: my base, where the home is none of those whose copies stand in for what the log no longer holds (baseHomes) and so was created later. nil where I hold a copy, and where one is missing: a home whose state is lost must not begin empty. nil too where a version before TM9 wrote the base record, which names no homes, until I name them (homes:) or compact again."
	(checkpoints includesKey: aHome) ifTrue: [ ^ nil ].
	base = 0 ifTrue: [ ^ 0 ].
	^ (baseHomes notNil and: [ (baseHomes includes: aHome) not ]) ifTrue: [ base ] ifFalse: [ nil ]
]
