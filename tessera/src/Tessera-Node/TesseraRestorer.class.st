"I ask the identity authority for the steps of a restoration, on behalf of a deployment's operator (TESSERA §6.4.3; TM9's slice 9g1), as TesseraAdministrator asks for its acts: over a channel of the machine whose directories this process holds, in the role of a caller to whom the deployment gave the right (TesseraAuthorityMain; TesseraAuthority restoredBy:bodiesGivenUpBy:). An administrator has it not by being one.

In their order: standing says what there is, the usable backups with their digests among it; reserve:lineage: names the new groups, the machines of each and the backup it starts from, and answers which homes no backup holds; makeIssuer writes the request for the trust root on the authority's machine, and beginIssuer takes what the root certified there; endLineage:for: fences the present lineage. That cannot be taken back, so it names both lineages, as standing and reserve:lineage: gave them, and is refused where another was reserved since. It ends every channel, mine too: the authority provisions this machine for the new lineage in the same step, and its answer names the two files that are carried here (TesseraTrustSetup takeIn:) before anything else is asked.

keep:of:lineage:in:copied: and lost:of:lineage: say of each old voter what became of its state, once no old lease can be in force: a reconciliation reads what was recorded so, and nothing else. recover:from:reading:like: brings back with it what the backup lacks, and has the new group begin from that. After the return to service settle:from:reading:like: has each home commit what they show about the requests of before.

Then, once the machines of the new groups have their backups and run, returnToService:accepting: declares the baseline, with the empty places by name; and at the end giveUpBodyOf:, by a right of its own, says that what the old voters retained is no longer kept.

Each answers lines for the operator, and may be asked again: a request's key is a digest of what it asks, and reserve:lineage: orders nothing where the very same is reserved (reserveAgain:lineage: does). What the authority refuses is signalled with its reason (TesseraAuthorityRefused)."
Class {
	#name : #TesseraRestorer,
	#superclass : #TesseraAdministrator,
	#category : 'Tessera-Node'
}

{ #category : #private }
TesseraRestorer >> step: aName argument: anArgument [
	"The answer to the step, under the digest of what it asks as its key."
	^ self step: aName argument: anArgument key: ((TesseraSha384 digestOf: (TesseraTce encode: { aName asString utf8Encoded. anArgument })) copyFrom: 1 to: 16)
]

{ #category : #private }
TesseraRestorer >> step: aName argument: anArgument key: aKey [
	^ self asking: [ :client | client step: aName argument: anArgument key: aKey within: TesseraProfile openingDeadlineMicros // 500 ]
]

{ #category : #steps }
TesseraRestorer >> standing [
	"What the authority records of the deployment's lineages, backups and places, in lines (TesseraAuthority standingOfLineages)."
	| what stream |
	what := self step: #standing argument: nil.
	stream := WriteStream on: String new.
	(what at: 3) do: [ :each | self putLineage: each of: what on: stream ].
	stream nextPutAll: 'usable backups: '; nextPutAll: (what at: 5) printString; cr.
	(what at: 11) do: [ :each | each last isNil ifFalse: [ stream nextPutAll: 'no machine of group '; nextPutAll: each first printString; nextPutAll: ' may begin yet: '; nextPutAll: each last utf8Decoded; cr ] ].
	(what at: 4) do: [ :each |
		stream
			nextPutAll: '  '; nextPutAll: (TesseraTce hexOf: each first);
			nextPutAll: ((each at: 2) isNil ifTrue: [ ', recovered from what was kept' ] ifFalse: [ ', by ' , (each at: 2) utf8Decoded ]);
			nextPutAll: ', lineage '; nextPutAll: (each at: 3) printString;
			nextPutAll: ', group '; nextPutAll: (each at: 4) printString;
			nextPutAll: ', through entry '; nextPutAll: (each at: 5) printString;
			nextPutAll: ', homes '; nextPutAll: (self listOf: (each at: 6)); cr ].
	(what at: 7) isEmpty ifFalse: [ stream nextPutAll: 'homes that no usable backup holds: '; nextPutAll: (self listOf: (what at: 7)); cr ].
	(what at: 8) > 0 ifTrue: [ stream nextPutAll: 'a lease of a fenced lineage may last another '; nextPutAll: ((what at: 8) + 999999 // 1000000) printString; nextPutAll: ' s'; cr ].
	^ stream contents
]

{ #category : #private }
TesseraRestorer >> putLineage: aLineage of: aStanding on: aStream [
	| number |
	number := aLineage first.
	aStream nextPutAll: 'lineage '; nextPutAll: number printString.
	number = (aStanding at: 2)
		ifTrue: [ aStream nextPutAll: ', reserved' ]
		ifFalse: [
			(aLineage at: 3) isNil
				ifTrue: [ aStream nextPutAll: ((aLineage at: 4) ifTrue: [ ', in service' ] ifFalse: [ ', waiting for its baseline' ]) ]
				ifFalse: [
					aStream nextPutAll: ', fenced through session '; nextPutAll: (aLineage at: 3) printString.
					(aLineage at: 5) ifFalse: [ aStream nextPutAll: ', its body given up' ] ] ].
	aStream cr.
	(aLineage at: 6) do: [ :group |
		aStream nextPutAll: '  group '; nextPutAll: group first printString; nextPutAll: ' on '; nextPutAll: (self listOf: ((group at: 2) collect: [ :each | each utf8Decoded ])).
		group last isNil ifFalse: [ aStream nextPutAll: ', from '; nextPutAll: (TesseraTce hexOf: group last) ].
		((aLineage at: 3) notNil and: [ aLineage at: 5 ]) ifTrue: [ self putKeptOf: group first lineage: number of: aStanding on: aStream ].
		number = aStanding first ifTrue: [ | empty |
			empty := ((aStanding at: 6) select: [ :each | each first = group first ]) collect: [ :each | each last utf8Decoded ].
			((aLineage at: 4) not and: [ empty notEmpty ]) ifTrue: [ aStream nextPutAll: '; not running yet: '; nextPutAll: (self listOf: empty) ] ].
		aStream cr ]
]

{ #category : #private }
TesseraRestorer >> putKeptOf: aGroup lineage: aNumber of: aStanding on: aStream [
	"What the deployment said of each old voter of the group, the ones that it has said nothing of last."
	| rows |
	rows := (((aStanding at: 10) detect: [ :each | each first = aNumber ]) at: 2) select: [ :each | each first = aGroup ].
	#(1 2 0 nil) with: #('; kept in place: ' '; kept as a copy: ' '; not kept: ' '; nothing said yet of ') do: [ :kind :words | | names |
		names := (rows select: [ :each | (each at: 4) = kind ]) collect: [ :each | (each at: 2) utf8Decoded ].
		names isEmpty ifFalse: [ aStream nextPutAll: words; nextPutAll: (self listOf: names) ] ]
]

{ #category : #private }
TesseraRestorer >> listOf: someObjects [
	"With commas between them, or that there are none; a String as it is, a number as it prints."
	| words |
	words := someObjects asArray collect: [ :each | each isString ifTrue: [ each ] ifFalse: [ each printString ] ].
	words isEmpty ifTrue: [ ^ 'none' ].
	^ (2 to: words size) inject: words first into: [ :line :index | line , ', ' , (words at: index) ]
]

{ #category : #steps }
TesseraRestorer >> reserve: someGroups lineage: aLineage [
	"Reserve a lineage to take the place of aLineage, the present one: someGroups are its groups, { number. the names of its machines. the digest of its backup, in hexadecimal as standing gives it } each. Nothing changes for the present lineage; a later reservation takes the place of this one, under another number. The very same again orders nothing, unless a home was created since."
	| groups what same |
	groups := self groupsFrom: someGroups.
	what := self step: #standing argument: nil.
	same := (what at: 3) anySatisfy: [ :each | each first = (what at: 2) and: [ (TesseraTce encode: (each at: 6)) = (TesseraTce encode: groups) ] ].
	(same and: [ what first = aLineage and: [ what at: 9 ] ]) ifTrue: [ ^ 'lineage ' , (what at: 2) printString , ' is reserved so already (reserveAgain:lineage: takes another in its place)' ].
	^ self reserveAgain: someGroups lineage: aLineage
]

{ #category : #private }
TesseraRestorer >> groupsFrom: someGroups [
	^ someGroups asArray collect: [ :each | {
		each first.
		((each at: 2) asArray collect: [ :name | name utf8Encoded ]).
		TesseraTce bytesFromHex: each last } ]
]

{ #category : #steps }
TesseraRestorer >> reserveAgain: someGroups lineage: aLineage [
	"reserve:lineage: though the very same is reserved: another lineage takes its place, with an issuer of its own, which the trust root certifies anew. For a next issuer whose key pair was lost, since the root certifies no second key for one lineage."
	| groups answer |
	groups := self groupsFrom: someGroups.
	answer := self step: #reserve argument: { aLineage. groups } key: self newKey.
	^ 'lineage ' , answer first printString , ' is reserved to take the place of lineage ' , aLineage printString
		, (answer last isEmpty ifTrue: [ '; every home is in a backup named' ] ifFalse: [ '; IN NO BACKUP NAMED, AND LOST WITH IT: homes ' , (self listOf: answer last) ])
]

{ #category : #private }
TesseraRestorer >> newKey [
	"For an act that may be ordered again later and mean something then."
	| random |
	random := Random new.
	^ ByteArray withAll: ((1 to: 16) collect: [ :each | (random nextInt: 256) - 1 ])
]

{ #category : #steps }
TesseraRestorer >> keep: aName of: aGroup lineage: aLineage in: aDirectory copied: aBoolean [
	"The state of the voter aName of group aGroup of the fenced lineage aLineage is retained: aDirectory, a name directly under this process's data directory, is the node's own, on the disk that it had (aBoolean false), or a copy of it (true) that was made after the wait which standing names. Whether that is so, and that nobody has started the node since, is the operator's word: neither can be seen in the files. I read the directory here, and refuse one that does not read whole; what stands in it now is what the reconciliation reads later, or it reads nothing of that voter."
	^ self keep: aName of: aGroup lineage: aLineage on: SystemData at: (TesseraGroupRecovery pathIn: aDirectory lineage: aLineage) copied: aBoolean
]

{ #category : #private }
TesseraRestorer >> keep: aName of: aGroup lineage: aLineage on: aDisk at: aPath copied: aBoolean [
	| what row directory voter |
	what := self step: #standing argument: nil.
	(what at: 8) > 0 ifTrue: [ ^ TesseraAuthorityRefused new signal: 'a lease of a fenced lineage may last another ' , ((what at: 8) + 999999 // 1000000) printString , ' s: what its voter writes until then would be missing' ].
	row := self rowOf: aName of: aGroup lineage: aLineage in: what.
	directory := TesseraKeptDirectory on: aDisk at: aPath node: row first.
	voter := directory voterOn: (row last at: 3).
	voter isRead ifFalse: [ ^ TesseraAuthorityRefused new signal: aPath , ' does not hold what ' , aName , ' left: ' , (self wordsFor: voter reason) ].
	self step: #keep argument: { aLineage. aGroup. aName utf8Encoded. aBoolean ifTrue: [ 2 ] ifFalse: [ 1 ]. directory digest } key: self newKey.
	^ aName , ' of group ' , aGroup printString , ' is kept ' , (aBoolean ifTrue: [ 'as a copy' ] ifFalse: [ 'in place' ])
		, ': its log from entry ' , (voter base + 1) printString , ' to ' , voter lastIndex printString
]

{ #category : #steps }
TesseraRestorer >> lost: aName of: aGroup lineage: aLineage [
	"The state of the voter aName of group aGroup of the fenced lineage aLineage is not retained: its disk is gone, it was started again, or the only copy was made too early. What it alone could have shown stays unknown for good. Where it is found after all, keep:of:lineage:in:copied: takes the place of this."
	self step: #keep argument: { aLineage. aGroup. aName utf8Encoded. 0. nil } key: self newKey.
	^ aName , ' of group ' , aGroup printString , ' is not kept'
]

{ #category : #steps }
TesseraRestorer >> recover: aGroup from: aFileName reading: someDirectories like: aNode [
	"The new group aGroup begins from what the old voters show beyond its backup (TesseraGroupRecovery). aFileName, the backup's file, and the directories of someDirectories, { the old machine's name -> its node's directory } each, lie in this process's data directory; aNode is told what the group's nodes are told (TesseraNodeMain), of which I take the homes. It may be asked again, with a voter more, from the file that it named, until a machine of the group has begun."
	^ self recover: aGroup from: aFileName reading: someDirectories like: aNode on: SystemData trust: connections trust
]

{ #category : #private }
TesseraRestorer >> recover: aGroup from: aFileName reading: someDirectories like: aNode on: aDisk trust: aTrust [
	| what recovery |
	what := self step: #standing argument: nil.
	recovery := TesseraGroupRecovery of: aGroup standing: what disk: aDisk.
	recovery from: aFileName reading: someDirectories homes: (self homesOf: aNode trust: aTrust); write.
	recovery isNews ifTrue: [ self step: #recover argument: { aGroup. what first. recovery state description bytes } ].
	^ recovery account
]

{ #category : #private }
TesseraRestorer >> homesOf: aNode trust: aTrust [
	"The homes' configurations in the present lineage, as the group's nodes make them."
	^ aNode configurationsFrom: (TesseraNodeMain facts: (self asking: [ :client | client facts ]) judgedBy: aTrust) trust: aTrust
]

{ #category : #steps }
TesseraRestorer >> settle: aGroup from: aFileName reading: someDirectories like: aNode [
	"Once the lineage is in service: each home of the new group aGroup commits what the voters of the lineage that ended last show about the requests of before (§6.4.4), so that one that never ran is answered so, and no longer as unknown. The same files as for recover:from:reading:like: are read again; aFileName is the one given there, or where a voter was found since, the one that the group began from. What that voter shows of requests that this group does not know is listed then: their changes are missing, and a person decides about each (decided:of:home:because:). I say what stays unknown, and it stays so for good once the body of that lineage is given up."
	^ self settle: aGroup lineage: nil from: aFileName reading: someDirectories like: aNode
]

{ #category : #steps }
TesseraRestorer >> settle: aGroup lineage: aLineageOrNil from: aFileName reading: someDirectories like: aNode [
	"settle:from:reading:like: for the voters of a lineage that ended earlier, and the sessions that it issued: aFileName is the state of it that went into the lineage after it."
	^ self settle: aGroup lineage: aLineageOrNil from: aFileName reading: someDirectories like: aNode on: SystemData trust: connections trust
]

{ #category : #private }
TesseraRestorer >> settle: aGroup lineage: aLineageOrNil from: aFileName reading: someDirectories like: aNode on: aDisk trust: aTrust [
	| recovery homes stream |
	recovery := TesseraGroupRecovery of: aGroup standing: (self step: #standing argument: nil) disk: aDisk.
	aLineageOrNil isNil ifFalse: [ recovery issuedIn: aLineageOrNil ].
	homes := self homesOf: aNode trust: aTrust.
	recovery from: aFileName reading: someDirectories homes: homes.
	stream := WriteStream on: String new.
	homes do: [ :each | self settle: each home of: aGroup by: recovery on: stream ].
	^ stream contents
]

{ #category : #private }
TesseraRestorer >> settle: aHome of: aGroup by: aRecovery on: aStream [
	"One home; what it refuses, or that it does not answer, is said, and the next one is asked all the same."
	| var doubtful refusals var count ended |
	doubtful := TesseraIdRuns fromRuns: #().
	refusals := OrderedCollection new.
	count := 0.
	(aRecovery ordersFor: aHome) do: [ :bytes | | result |
		result := [ self order: bytes home: aHome of: aGroup ] on: TesseraAuthorityRefused do: [ :e | e return: { 2. e messageText utf8Encoded } ].
		result first = 1
			ifTrue: [
				doubtful := doubtful union: (TesseraIdRuns fromRuns: (result at: 2)).
				refusals addAll: (result at: 3).
				count := result last ]
			ifFalse: [ refusals add: (result at: 2) ] ].
	aStream nextPutAll: 'home '; print: aHome; cr.
	refusals do: [ :each | aStream nextPutAll: '  NOT ALL OF IT WAS TAKEN: '; nextPutAll: each utf8Decoded; cr ].
	self
		putRuns: (aRecovery openAt: aHome) titled: '  STILL UNKNOWN, since the old voters read do not show which of them ran: requests of before under the sessions ' on: aStream;
		putRuns: doubtful runs titled: '  STILL UNKNOWN, since this home holds other requests under them than the old voters show: those under the sessions ' on: aStream.
	(refusals isEmpty and: [ (aRecovery openAt: aHome) isEmpty and: [ doubtful isEmpty ] ])
		ifTrue: [ aStream nextPutAll: '  every request of before is answered as what became of it'; cr ].
	ended := aRecovery endedAt: aHome.
	self putEnded: ended on: aStream.
	count > 0 ifTrue: [ aStream nextPutAll: '  requests that ended after the state that this group began from, and about which nobody has decided: '; print: count; nextPutAll: ' (late:home:)'; cr ]
]

{ #category : #private }
TesseraRestorer >> putRuns: someRuns titled: aString on: aStream [
	someRuns isEmpty ifTrue: [ ^ self ].
	aStream nextPutAll: aString; nextPutAll: (self listOf: ((someRuns asArray copyFrom: 1 to: (someRuns size min: 20)) collect: [ :run | run first = run last ifTrue: [ run first printString ] ifFalse: [ run first printString , ' to ' , run last printString ] ])).
	someRuns size > 20 ifTrue: [ aStream nextPutAll: ' and '; print: someRuns size - 20; nextPutAll: ' runs more' ].
	aStream cr
]

{ #category : #private }
TesseraRestorer >> putEnded: aPair on: aStream [
	"What the old group had finished, and thrown the results away of (TesseraReconciliation endedOf:since:from:through:): nobody can record it at the home, so this is where the deployment hears of it."
	aPair first do: [ :each |
		aStream nextPutAll: '  MISSING, AND ITS RESULT IS KEPT NOWHERE, so carried out or refused: a request'.
		(each at: 2) isNil
			ifTrue: [ aStream nextPutAll: ' under the session '; print: each first; nextPutAll: ' of which no log has the entry any more' ]
			ifFalse: [ self putKey: (TesseraTce decode: (each at: 2)) on: aStream ].
		aStream cr.
		self putWork: each last on: aStream ].
	self putRuns: aPair last titled: '  MAY BE MISSING, since the old group had closed them and kept no request of theirs: whatever ran after the backup under the sessions ' on: aStream
]

{ #category : #private }
TesseraRestorer >> putKey: aKey on: aStream [
	aStream nextPutAll: ' of '; nextPutAll: (self textOf: (aKey at: 4)); nextPutAll: ', session '; print: (aKey at: 5); nextPutAll: ', token '; nextPutAll: (self textOf: (aKey at: 6))
]

{ #category : #private }
TesseraRestorer >> putWork: aBindingOrNil on: aStream [
	"What was asked, so that a person can ask it again: the operation and its arguments."
	| binding |
	aBindingOrNil isNil ifTrue: [ aStream nextPutAll: '    what it asked for stands in no log that was read'; cr. ^ self ].
	binding := TesseraTce decode: aBindingOrNil.
	aStream nextPutAll: '    it asked for '; nextPutAll: (self textOf: (binding at: 3)); nextPutAll: ' with '; nextPutAll: (self textOf: (binding at: 4)); cr
]

{ #category : #private }
TesseraRestorer >> textOf: aStructure [
	"A decoded structure for a person to read: bytes that are printable text as text, others in hexadecimal; cut after 400 characters."
	| stream text |
	stream := WriteStream on: String new.
	self putStructure: aStructure on: stream.
	text := stream contents.
	^ text size > 400 ifTrue: [ (text copyFrom: 1 to: 400) , '...' ] ifFalse: [ text ]
]

{ #category : #private }
TesseraRestorer >> putStructure: aStructure on: aStream [
	aStructure class == ByteArray ifTrue: [
		^ aStream nextPutAll: ((aStructure notEmpty and: [ aStructure allSatisfy: [ :each | each between: 32 and: 126 ] ])
			ifTrue: [ aStructure utf8Decoded ]
			ifFalse: [ TesseraTce hexOf: (aStructure copyFrom: 1 to: (aStructure size min: 200)) ]) ].
	aStructure isArray ifFalse: [ ^ aStream print: aStructure ].
	aStream nextPut: $(.
	1 to: aStructure size do: [ :i |
		i > 1 ifTrue: [ aStream nextPut: Character space ].
		self putStructure: (aStructure at: i) on: aStream ].
	aStream nextPut: $)
]

{ #category : #private }
TesseraRestorer >> putLate: someFindings on: aStream [
	"The findings that nobody has decided about yet (TesseraHome lateReport), as the approved formats have the deployment's list: the key, the old lineage and the revision, what became of it, what it asked for, and the effects that are held. One that was refused changed nothing, and lacks nothing."
	someFindings do: [ :each | | late receipt isRefused |
		late := TesseraTce decode: each first.
		receipt := TesseraTce decode: (each at: 3).
		isRefused := (TesseraTce decode: (each at: 2)) first = 21.
		aStream nextPutAll: (isRefused ifTrue: [ '  refused, and nothing is missing: a request' ] ifFalse: [ '  CARRIED OUT, AND ITS CHANGE IS MISSING: a request' ]).
		self putKey: (late at: 2) on: aStream.
		aStream nextPutAll: ', in lineage '; print: (late at: 3); cr.
		self putWork: each last on: aStream.
		isRefused ifFalse: [
			aStream nextPutAll: '    its result: '; nextPutAll: (self textOf: (TesseraTce decode: (each at: 2))); cr.
			(each at: 4) do: [ :effect | aStream nextPutAll: '    AN EFFECT IS HELD HERE AND NOT SENT AGAIN; look for it at the recipient first: '; nextPutAll: (TesseraTce hexOf: effect first); nextPutAll: ', '; nextPutAll: (self textOf: (TesseraTce decode: effect last)); cr ] ].
		aStream nextPutAll: '    its receipt: '; nextPutAll: (self textOf: receipt); cr.
		aStream nextPutAll: '    to decide about it: '; nextPutAll: (TesseraTce hexOf: (TesseraTce encode: (late at: 2))); cr ]
]

{ #category : #steps }
TesseraRestorer >> late: aGroup home: aHome [
	"The requests of before that were found to have ended after the group had gone on without them, and about which nobody has decided; asked for page by page."
	| stream var from var count |
	stream := WriteStream on: String new.
	from := 1.
	count := 1.
	[ from <= count ] whileTrue: [ | result |
		result := self order: (TesseraTce encode: { 0. self newKey. from }) home: aHome of: aGroup.
		result first = 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: (result at: 2) utf8Decoded ].
		count := result last.
		from := (result at: 4) isEmpty ifTrue: [ count + 1 ] ifFalse: [ from + (result at: 4) size ].
		self putLate: (result at: 4) on: stream ].
	count = 0 ifTrue: [ stream nextPutAll: 'none'; cr ].
	^ stream contents
]

{ #category : #steps }
TesseraRestorer >> decided: aKeyInHex of: aGroup home: aHome because: aText [
	"A person has decided about that finding: whether the work is done again as a new request, and that its effects are not sent from here. It leaves the list; its answer stays what it is. aText is for the deployment's own books; its digest stands in the home's log."
	| result |
	result := self order: (TesseraTce encode: { 2. TesseraTce bytesFromHex: aKeyInHex. TesseraSha384 digestOf: aText utf8Encoded }) home: aHome of: aGroup.
	result first = 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: (result at: 2) utf8Decoded ].
	^ 'decided; still open: ' , result last printString
]

{ #category : #private }
TesseraRestorer >> order: someBytes home: aHome of: aGroup [
	"The result of aHome for the order (TesseraHome carryOut:), asked for until the node that leads the group has brought it, two minutes at most."
	| deadline key |
	deadline := SystemClock monotonicMillis + 120000.
	key := (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		(self step: #settle argument: { aGroup. aHome. someBytes } key: key) ifNotNil: [ :bytes | ^ TesseraTce decode: bytes ].
		self rest ].
	^ TesseraAuthorityRefused new signal: 'home ' , aHome printString , ' did not answer: does its group have a leader? What was ordered may be ordered again'
]

{ #category : #private }
TesseraRestorer >> rest [
	SystemClock sleepMillis: 500
]

{ #category : #private }
TesseraRestorer >> rowOf: aName of: aGroup lineage: aLineage in: aStanding [
	"{ the voter's number in its group. its row }, as aStanding tells them (TesseraLineages keptOf:)."
	(aStanding at: 10) do: [ :each | each first = aLineage ifTrue: [ | rows |
		rows := ((each at: 2) select: [ :row | row first = aGroup ]) asArray.
		1 to: rows size do: [ :i | ((rows at: i) at: 2) utf8Decoded = aName ifTrue: [ ^ { i. rows at: i } ] ] ] ].
	^ TesseraAuthorityRefused new signal: 'no fenced lineage ' , aLineage printString , ' with ' , aName , ' in its group ' , aGroup printString
]

{ #category : #private }
TesseraRestorer >> wordsFor: aReason [
	"Why a directory could not be read as that voter's (TesseraRetainedVoter reason), for the operator."
	aReason == #wiped ifTrue: [ ^ 'no voter wrote there' ].
	aReason == #anotherStorage ifTrue: [ ^ 'it is another storage than the one that the authority gave leases to' ].
	aReason == #homesUnknown ifTrue: [ ^ 'an earlier version shortened its log and did not record which homes it held' ].
	aReason == #termsFall ifTrue: [ ^ 'the terms in its log fall, so the storage is damaged or the program has a fault' ].
	^ 'a file of it is damaged, missing or another node''s'
]

{ #category : #steps }
TesseraRestorer >> makeIssuer [
	"The request for the trust root, written on the authority's machine; the digests that the operator compares there."
	^ (self step: #makeIssuer argument: nil) utf8Decoded
]

{ #category : #steps }
TesseraRestorer >> beginIssuer [
	"What the trust root certified, carried back to the authority's machine, is taken in there."
	^ (self step: #beginIssuer argument: nil) utf8Decoded
]

{ #category : #steps }
TesseraRestorer >> endLineage: aLineage for: aReservedLineage [
	"End aLineage for good and begin aReservedLineage. Where the answer is lost with my channel nobody can ask again: the authority's own words, on its Transcript, tell which lineage it serves."
	| answer |
	answer := self step: #fence argument: { aLineage. aReservedLineage }.
	^ 'lineage ' , aLineage printString , ' has ended, and lineage ' , aReservedLineage printString , ' begun. ' , answer last utf8Decoded
]

{ #category : #steps }
TesseraRestorer >> returnToService: aLineage accepting: someNames [
	"Declare the baseline of aLineage; someNames are the machines whose empty places the deployment accepts, which have to be the very ones that standing names."
	| what places |
	what := self step: #standing argument: nil.
	places := OrderedCollection new.
	(what at: 3) do: [ :lineage | lineage first = aLineage ifTrue: [
		(lineage at: 6) do: [ :group | (group at: 2) do: [ :machine |
			(someNames includes: machine utf8Decoded) ifTrue: [ places add: { group first. machine } ] ] ] ] ].
	places size = someNames size ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a name among them is of no machine of lineage ' , aLineage printString ].
	self step: #declare argument: { aLineage. places asArray }.
	^ 'lineage ' , aLineage printString , ' is in service'
]

{ #category : #steps }
TesseraRestorer >> giveUpBodyOf: aLineage [
	"What the voters of aLineage, a fenced one, retained counts as not kept from now on: what they could still have settled stays open for good."
	self step: #surrender argument: aLineage.
	^ 'the body of lineage ' , aLineage printString , ' is given up'
]

{ #category : #steps }
TesseraRestorer >> destroyed: aDigestInHex [
	"The backup of that digest was destroyed: no lineage starts from it any more."
	self step: #destroy argument: (TesseraTce bytesFromHex: aDigestInHex).
	^ 'the backup ' , aDigestInHex , ' counts as destroyed'
]
