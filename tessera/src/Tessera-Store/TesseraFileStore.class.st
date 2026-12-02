"I am a voter's durable state in files (the TESSERA session's TM3 design, slice 3b; TESSERA §2.1, §7.3), TesseraMemoryStore's protocol over a disk: the class SystemData, whose data directory a process is granted (hood item H5), or any object with its class-side protocol (TesseraMemoryDisk in the tests). Under my prefix (raft by default) I keep the term-and-vote record in two copies, vote-1 and vote-2, each replaced atomically, the first before the second, the log as segment files log/<first index in 12 digits>, a new one begun when the next record would take the last one past segmentBytes, and the home's latest full checkpoint (§5.1; TM4's slice 4b) in the file checkpoint, replaced atomically: the canonical encoding of { home. cut. C. content }, read back and verified before its manifest { home. cut. C } is reported, and verified again on open and whenever its content is read; a damaged copy is neither reported nor loaded. A record is its body's length in four bytes, the most significant first, the first 8 bytes of their checksum, the body — the canonical encoding (TCE-1) of an entry's fields, its own checksum among them, or of { term. vote. epoch } — and the body's checksum C (16 bytes). An append is synced before it is acknowledged. I verify every record I read, on open and whenever an entry is asked for. On open, a record cut short at the end of the last segment — what a process killed in an append leaves, never acknowledged — is cut away (§7.3). Any other damage stops me, at the tail too, since a torn write cannot be told from damage to the last acknowledged record and only stopping is safe: a failed checksum, an undecodable record, an entry out of place, a short record before the end, a damaged or missing copy of the term and vote. Stopped, I serve nothing (TesseraLogFault) until rebuilt from the node's peers (§2.1: never skip, truncate or guess). rebuild keeps the term and vote of an intact copy, so that the node never votes twice in a term, and refuses when neither copy is intact; it drops the checkpoint with the log. One writer at a time within the process (attach:, detach:); two processes over one data directory are outside the fault budget (§2.1), and a deployment gives each node its own. withholdCheckpoints: takes checkpoint storage away for §7.3's case."
Class {
	#name : #TesseraFileStore,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'disk', 'prefix', 'segmentBytes', 'quota', 'writer', 'segments', 'tailSize', 'locations', 'term', 'vote', 'epoch', 'voteKnown', 'used', 'fault', 'checkpoint', 'withheld' ],
	#category : 'Tessera-Store'
}

{ #category : #records }
TesseraFileStore class >> bodyOf: anEntry [
	"The canonical encoding (TCE-1) of anEntry's seven fields (TesseraLogEntry fields), its checksum among them."
	^ TesseraTce encode: anEntry fields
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
TesseraFileStore class >> bodyOfTerm: aTerm vote: aVote epoch: anEpoch [
	"The canonical encoding of the term-and-vote record, a vote that is a Symbol (#abstain) by its UTF-8 bytes, since the canonical encoding has no Symbol."
	^ TesseraTce encode: { aTerm. (aVote isSymbol ifTrue: [ aVote asString utf8Encoded ] ifFalse: [ aVote ]). anEpoch }
]

{ #category : #records }
TesseraFileStore class >> checksumOf: someBytes size: aCount [
	"The first aCount bytes of H (SHA-384), whose first 16 are C (edition 16, R0)."
	^ (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: aCount
]

{ #category : #records }
TesseraFileStore class >> entryOfRecord: aRecord [
	"The entry a whole record holds, verified: the record's checksum, then the entry's own (TesseraLogEntry fromFields:); nil when anything fails."
	| body fields |
	body := self bodyOfRecord: aRecord.
	body isNil ifTrue: [ ^ nil ].
	fields := [ TesseraTce decode: body ] on: Error do: [ :e | e return: nil ].
	^ TesseraLogEntry fromFields: fields
]

{ #category : #records }
TesseraFileStore class >> headerOf: aSize [
	"A record's header: aSize, its body's length, in four bytes, the most significant first, and the first 8 bytes of their checksum, so that a damaged length is found before it is used."
	| length |
	length := ByteArray withAll: { (aSize bitShift: -24) bitAnd: 255. (aSize bitShift: -16) bitAnd: 255. (aSize bitShift: -8) bitAnd: 255. aSize bitAnd: 255 }.
	^ length , (self checksumOf: length size: 8)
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
	"A record: its header, aBody, and aBody's checksum C."
	^ (self headerOf: aBody size) , aBody , (self checksumOf: aBody size: 16)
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
	"{ term. vote. epoch } that a whole term-and-vote record holds, verified; nil when anything fails."
	| body fields |
	body := self bodyOfRecord: aRecord.
	body isNil ifTrue: [ ^ nil ].
	fields := [ TesseraTce decode: body ] on: Error do: [ :e | nil ].
	((fields isKindOf: Array) and: [ fields size = 3 and: [ (fields at: 1) isInteger and: [ (fields at: 3) isInteger ] ] ]) ifFalse: [ ^ nil ].
	^ { fields at: 1. ((fields at: 2) = 'abstain' utf8Encoded ifTrue: [ #abstain ] ifFalse: [ fields at: 2 ]). fields at: 3 }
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
	"The entries from anIndex on, each verified as it is read."
	^ ((anIndex to: locations size) collect: [ :i | self entryAt: i ]) asArray
]

{ #category : #log }
TesseraFileStore >> entryAt: anIndex [
	"The entry at anIndex, read and verified (§2.1): one that fails stops me."
	| location entry |
	self checkReadable.
	location := locations at: anIndex.
	entry := self class entryOfRecord: (disk read: (location at: 1) from: (location at: 2) count: (location at: 3)).
	(entry notNil and: [ entry index = anIndex ]) ifFalse: [
		self stopWith: 'entry ' , anIndex printString , ' of node ' , node printString , ' fails its checksum: the node stops'.
		^ self checkReadable ].
	^ entry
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
	^ locations size
]

{ #category : #log }
TesseraFileStore >> lastTerm [
	"The term of the last entry, 0 when there is none."
	^ locations isEmpty ifTrue: [ 0 ] ifFalse: [ (self entryAt: locations size) term ]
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
	"Recover from the disk (§7.3): the two copies of the term-and-vote record, then every segment of the log, each record read and verified, then the checkpoint, verified. A torn tail of the last segment is cut; any other damage to the log or the record stops me (stopWith:), and I serve nothing until rebuilt (§2.1); a damaged checkpoint is held as none. A disk with neither copy and no log is a fresh node's: term 0, no vote, epoch 0, written at once."
	| absent |
	segments := OrderedCollection new.
	locations := OrderedCollection new.
	tailSize := 0.
	used := 0.
	fault := nil.
	term := 0.
	vote := nil.
	epoch := 0.
	voteKnown := false.
	checkpoint := nil.
	self removeStrayFilesIn: prefix.
	absent := self openTermAndVote.
	self openLog.
	checkpoint := self readCheckpoint ifNotNil: [ :held | { held first. held at: 2. held at: 3 } asReadOnlyCopy ].
	(absent and: [ fault isNil ]) ifTrue: [
		locations isEmpty
			ifTrue: [ self writeTerm: 0 vote: nil ]
			ifFalse: [ self stopWith: 'node ' , node printString , ' has log entries but no term-and-vote record: it stops' ] ]
]

{ #category : #opening }
TesseraFileStore >> openLog [
	"Every segment of the log in the order of its first index, each continuing the one before. A file a crashed replace left (its name begins with a dot) is deleted; any other entry that is no segment stops me."
	| names |
	names := OrderedCollection new.
	(disk list: self logDirectory) do: [ :each |
		(each value not and: [ each key beginsWith: '.' ])
			ifTrue: [ disk delete: self logDirectory , '/' , each key ]
			ifFalse: [
				(each value not and: [ self class isSegmentName: each key ]) ifFalse: [ ^ self stopWith: 'an unknown entry ' , each key printString , ' in the log of node ' , node printString , ': it stops' ].
				names add: each key ] ].
	1 to: names size do: [ :i | fault isNil ifTrue: [ self openSegment: (names at: i) last: i = names size ] ]
]

{ #category : #opening }
TesseraFileStore >> openSegment: aName last: isLast [
	"Read and verify every record of the segment aName (§7.3). An empty segment — one a truncation emptied and a crash kept — is deleted."
	| path size bytes var offset |
	path := self logDirectory , '/' , aName.
	size := disk sizeOf: path.
	size = 0 ifTrue: [
		disk delete: path.
		^ self ].
	aName asInteger = (locations size + 1) ifFalse: [ ^ self stopWith: 'segment ' , aName , ' of node ' , node printString , ' does not continue its log at entry ' , (locations size + 1) printString , ': it stops' ].
	segments add: { aName asInteger. path }.
	bytes := self readWhole: path size: size.
	offset := 0.
	[ offset < bytes size ] whileTrue: [ | length end entry |
		bytes size - offset < 12 ifTrue: [ ^ self tornAt: offset of: path last: isLast ].
		length := self class lengthOf: (bytes copyFrom: offset + 1 to: offset + 12).
		length isNil ifTrue: [ ^ self stopWith: 'the record at byte ' , offset printString , ' of ' , path , ' has a damaged header: node ' , node printString , ' stops' ].
		end := offset + length + self class overhead.
		end > bytes size ifTrue: [ ^ self tornAt: offset of: path last: isLast ].
		entry := self class entryOfRecord: (bytes copyFrom: offset + 1 to: end).
		entry isNil ifTrue: [ ^ self stopWith: 'the record at byte ' , offset printString , ' of ' , path , ' fails its checksum: node ' , node printString , ' stops' ].
		entry index = (locations size + 1) ifFalse: [ ^ self stopWith: 'the record at byte ' , offset printString , ' of ' , path , ' holds entry ' , entry index printString , ' where entry ' , (locations size + 1) printString , ' belongs: node ' , node printString , ' stops' ].
		locations add: { path. offset. end - offset. entry payload size }.
		used := used + entry payload size.
		offset := end ].
	tailSize := offset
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
		disk replace: paths last bytes: (self class recordOf: (self class bodyOfTerm: (first at: 1) vote: (first at: 2) epoch: (first at: 3))) ].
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
	"The first aSize bytes of the file at aPath, read in parts of at most 16 MiB."
	| var bytes var offset |
	bytes := ByteArray new.
	offset := 0.
	[ offset < aSize ] whileTrue: [ | part |
		part := disk read: aPath from: offset count: (aSize - offset min: 16777216).
		part isEmpty ifTrue: [ ^ bytes ].
		bytes := bytes , part.
		offset := offset + part size ].
	^ bytes
]

{ #category : #faults }
TesseraFileStore >> rebuild [
	"Empty the log and the checkpoint for a catch-up from the node's peers, under the node's identity, the epoch counted (§2.1), so that a rebuilt voter is told apart from a disk reverted to an earlier state. The term and vote stay as an intact copy of their record holds them, so that the node never votes twice in a term; with neither copy intact the terms it voted in are unknown, and I refuse (TesseraStoreRefused): the node needs its operator."
	voteKnown ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no intact copy of its term and vote and cannot be rebuilt by itself' ].
	(disk list: self logDirectory) do: [ :each | each value ifFalse: [ self drop: self logDirectory , '/' , each key ] ].
	(disk sizeOf: self checkpointPath) ifNotNil: [ :size | self drop: self checkpointPath ].
	checkpoint := nil.
	segments := OrderedCollection new.
	locations := OrderedCollection new.
	tailSize := 0.
	used := 0.
	fault := nil.
	writer := nil.
	epoch := epoch + 1.
	self writeTerm: term vote: vote.
	^ epoch
]

{ #category : #opening }
TesseraFileStore >> removeStrayFilesIn: aDirectory [
	"Delete the files a crashed replace left in aDirectory: their names begin with a dot."
	(disk list: aDirectory) do: [ :each |
		(each value not and: [ each key beginsWith: '.' ]) ifTrue: [ disk delete: aDirectory , '/' , each key ] ]
]

{ #category : #log }
TesseraFileStore >> resetTailSize [
	tailSize := locations isEmpty ifTrue: [ 0 ] ifFalse: [ (locations last at: 2) + (locations last at: 3) ]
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
	"Drop the entries from anIndex on (Raft: a follower's suffix that conflicts with its leader's log): the later segments emptied, then deleted, the last first, then the segment holding anIndex cut at its record, each synced, so that a crash leaves a prefix of the log."
	| location path |
	self checkWriter: anIncarnation.
	anIndex > locations size ifTrue: [ ^ locations size ].
	location := locations at: (anIndex max: 1).
	path := location at: 1.
	[ (segments last at: 2) = path ] whileFalse: [ self drop: (segments removeLast at: 2) ].
	(location at: 2) = 0
		ifTrue: [ self drop: (segments removeLast at: 2) ]
		ifFalse: [ disk truncate: path to: (location at: 2) ].
	[ locations size >= (anIndex max: 1) ] whileTrue: [ used := used - locations removeLast last ].
	self resetTailSize.
	^ locations size
]

{ #category : #accessing }
TesseraFileStore >> used [
	^ used
]

{ #category : #opening }
TesseraFileStore >> vote: aTriple equals: anotherTriple [
	^ (1 to: 3) allSatisfy: [ :i | (aTriple at: i) = (anotherTriple at: i) ]
]

{ #category : #paths }
TesseraFileStore >> votePaths [
	^ { prefix , '/vote-1'. prefix , '/vote-2' }
]

{ #category : #'term and vote' }
TesseraFileStore >> writeTerm: aTerm vote: aVote [
	"Replace both copies of the record, the first before the second, each atomically; a failure stops me."
	| record var done |
	record := self class recordOf: (self class bodyOfTerm: aTerm vote: aVote epoch: epoch).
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
	"Acknowledge anEntry, the next one, durably: its record appended and synced before I answer. Refused before effect past the quota (§2.4), and for an entry that fails its own checksum, which would stop me when read; a failed or unexpected write stops me, since the file's end is then unknown."
	| record path var done var answered |
	self checkWriter: anIncarnation.
	anEntry index = (locations size + 1) ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' is not the next one' ].
	used + anEntry payload size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	anEntry isIntact ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' fails its checksum and is not stored' ].
	record := self class recordOf: (self class bodyOf: anEntry).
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
	locations add: { path. tailSize. record size. anEntry payload size }.
	tailSize := answered.
	used := used + anEntry payload size.
	^ anEntry index
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointBytes [
	"The content of the copy I hold, verified as it is read; nil when I hold none or it fails its checksum now."
	checkpoint ifNil: [ ^ nil ].
	^ self readCheckpoint ifNotNil: [ :held | (held at: 2) = (checkpoint at: 2) ifTrue: [ held at: 4 ] ifFalse: [ nil ] ]
]

{ #category : #checkpoints }
TesseraFileStore >> checkpointManifest [
	"{ home. cut. C } of the copy I hold, as verified when it was written or opened; nil when I hold none."
	^ checkpoint
]

{ #category : #paths }
TesseraFileStore >> checkpointPath [
	^ prefix , '/checkpoint'
]

{ #category : #checkpoints }
TesseraFileStore >> putCheckpoint: someBytes home: aHome cut: anIndex by: anIncarnation [
	"Keep aHome's checkpoint content as of cut anIndex in place of the copy before it — the file replaced atomically, then read back and verified — and answer its manifest { home. cut. C }. Refused before effect while checkpoint storage is withheld (§7.3) or when the quota cannot hold it (§2.4); a copy no later than the one held changes nothing."
	| sum held |
	self checkWriter: anIncarnation.
	withheld ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no checkpoint storage' ].
	(checkpoint notNil and: [ (checkpoint at: 2) >= anIndex ]) ifTrue: [ ^ checkpoint ].
	used + someBytes size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	sum := (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16.
	disk replace: self checkpointPath bytes: (TesseraTce encode: { aHome. anIndex. sum. someBytes }).
	held := self readCheckpoint.
	(held notNil and: [ (held at: 2) = anIndex and: [ (held at: 3) = sum ] ]) ifFalse: [
		checkpoint := nil.
		^ TesseraStoreRefused new signal: 'node ' , node printString , ' could not read back its checkpoint' ].
	checkpoint := { aHome. anIndex. sum } asReadOnlyCopy.
	^ checkpoint
]

{ #category : #checkpoints }
TesseraFileStore >> readCheckpoint [
	"{ home. cut. C. content } of the checkpoint file, verified; nil when there is none, or when it does not decode or its content fails C."
	| size fields |
	size := disk sizeOf: self checkpointPath.
	size isNil ifTrue: [ ^ nil ].
	fields := [ TesseraTce decode: (self readWhole: self checkpointPath size: size) ] on: Error do: [ :e | e return: nil ].
	((fields isKindOf: Array) and: [ fields size = 4 and: [ (fields at: 4) isKindOf: ByteArray ] ]) ifFalse: [ ^ nil ].
	((TesseraSha384 digestOf: (fields at: 4)) copyFrom: 1 to: 16) = (fields at: 3) ifFalse: [ ^ nil ].
	^ fields
]

{ #category : #faults }
TesseraFileStore >> withholdCheckpoints: aBoolean [
	"Take checkpoint storage away (aBoolean true), or give it back: §7.3's 'Checkpoints withheld'."
	withheld := aBoolean
]
