"I ask the identity authority for the steps of a restoration, on behalf of a deployment's operator (TESSERA §6.4.3; TM9's slice 9g1), as TesseraAdministrator asks for its acts: over a channel of the machine whose directories this process holds, in the role of a caller to whom the deployment gave the right (TesseraAuthorityMain; TesseraAuthority restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder:). An administrator has it not by being one.

In their order: standing says what there is, the usable backups with their digests among it; reserve:lineage: names the new groups, the machines of each and the backup it starts from, and answers which homes no backup holds (unreserve: takes that back before the fence); makeIssuer writes the request for the trust root on the authority's machine, and beginIssuer takes what the root certified there; endLineage:for: fences the present lineage. That cannot be taken back, so it names both lineages, as standing and reserve:lineage: gave them, and is refused where another was reserved since. It ends every channel, mine too: the authority provisions this machine for the new lineage in the same step, and its answer names the two files that are carried here (TesseraTrustSetup takeIn:) before anything else is asked.

keep:of:lineage:in:as: and lost:of:lineage: say of each old voter what became of its state: a reconciliation reads what was recorded so, and nothing else. recover:from:reading:like: brings back with it what the backup lacks, and has the new group begin from that. No machine of it may begin before. Once the machines of the new groups have their backups and run, returnToService:accepting: declares the baseline, with the empty places by name. After that settle:from:reading:like: has each home commit what the old voters show about the requests of before; and at the end giveUpBodyOf:, by a right of its own, says that what they retained is no longer kept, once nothing needs it any more; the deployment's policy says whether backups are waited for (TesseraTrustSetup keepOldData:).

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
	stream nextPutAll: 'old data are kept '; nextPutAll: (TesseraLineages wordsForRetention: ((what at: 16) ifTrue: [ #whileABackupNeedsThem ] ifFalse: [ #untilSettled ])); cr.
	(what at: 11) do: [ :each | (each at: 3) isNil ifFalse: [ stream nextPutAll: 'no machine of group '; nextPutAll: each first printString; nextPutAll: ' may begin yet: '; nextPutAll: (each at: 3) utf8Decoded; cr ] ].
	(what at: 17) do: [ :each | stream
		nextPutAll: 'what the machines of lineage '; print: each first;
		nextPutAll: ((each at: 3) isNil
			ifTrue: [ each last = 0
				ifTrue: [ ' kept is not needed any more (giveUpBodyOf:)' ]
				ifFalse: [ ' kept is not waited for by this deployment''s policy (giveUpBodyOf:), though ' , each last printString , ' of the backups that may still be restored are not known to hold what was settled' ] ]
			ifFalse: [ ' kept may still be needed: ' , (each at: 3) utf8Decoded ]); cr ].
	(what at: 4) with: (what at: 18) do: [ :each :gone |
		stream
			nextPutAll: '  '; nextPutAll: (TesseraTce hexOf: each first);
			nextPutAll: ((each at: 2) isNil ifTrue: [ ', recovered from what was kept' ] ifFalse: [ ', by ' , (each at: 2) utf8Decoded ]);
			nextPutAll: ', lineage '; nextPutAll: (each at: 3) printString;
			nextPutAll: ', group '; nextPutAll: (each at: 4) printString;
			nextPutAll: ', through entry '; nextPutAll: (each at: 5) printString;
			nextPutAll: ', homes '; nextPutAll: (self listOf: (each at: 6));
			nextPutAll: (gone isEmpty ifTrue: [ '' ] ifFalse: [ '; NOT KNOWN TO HOLD all that became of the requests of before, which the old data of lineage ' , (self listOf: gone) , ' might have shown: they are given up' ]); cr ].
	(what at: 7) isEmpty ifFalse: [ stream nextPutAll: 'homes that no usable backup holds: '; nextPutAll: (self listOf: (what at: 7)); cr ].
	(what at: 8) > 0 ifTrue: [ stream nextPutAll: 'a lease of a fenced lineage may last another '; nextPutAll: ((what at: 8) + 999999 // 1000000) printString; nextPutAll: ' s'; cr ].
	(what at: 15) ifTrue: [ stream nextPutAll: 'this deployment has declared that one person may restore and decide about what was lost'; cr ].
	self putOrders: (what at: 13) of: (what at: 14) on: stream.
	^ stream contents
]

{ #category : #private }
TesseraRestorer >> putOrders: someOrders of: aCount on: aStream [
	"Who had the homes say what of the requests of before (TesseraLineages orders): the authority keeps it for good."
	aCount = 0 ifTrue: [ ^ self ].
	aStream nextPutAll: 'orders that homes were given: '; print: aCount.
	aCount > someOrders size ifTrue: [ aStream nextPutAll: ', the last '; print: someOrders size ].
	aStream cr.
	someOrders do: [ :each |
		aStream nextPutAll: '  '; nextPutAll: each first utf8Decoded; nextPutAll: ', home '; print: (each at: 4); nextPutAll: ' of group '; print: (each at: 3); nextPutAll: ' in lineage '; print: (each at: 2).
		(each at: 5) = 1
			ifTrue: [ aStream nextPutAll: ': what the old machines show, evidence '; nextPutAll: (TesseraTce hexOf: (each at: 7)) ]
			ifFalse: [
				aStream nextPutAll: ': decided about a request'.
				self putKey: (TesseraTce decode: (each at: 6)) on: aStream.
				aStream nextPutAll: ', for the reason with the digest '; nextPutAll: (TesseraTce hexOf: (each at: 7)).
				(each at: 9) ifTrue: [ aStream nextPutAll: ', having had a part in the restoration, as declared' ].
				aStream nextPutAll: (each last ifTrue: [ '; the home has carried it out' ] ifFalse: [ '; NO HOME HAS CONFIRMED IT' ]) ].
		aStream cr ]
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
	"What the deployment said of each old voter of the group, the ones that it has said nothing of last; not of one that never had a storage here, and so shows nothing."
	| rows |
	rows := (((aStanding at: 10) detect: [ :each | each first = aNumber ]) at: 2) select: [ :each | each first = aGroup ].
	#(1 2 3 0 nil) with: #('; kept on its own disk: ' '; kept as a copy: ' '; kept as an early copy: ' '; not kept: ' '; nothing said yet of ') do: [ :kind :words | | names |
		names := (rows select: [ :each | (each at: 4) = kind and: [ kind notNil or: [ (each at: 3) notNil ] ] ]) collect: [ :each | (each at: 2) utf8Decoded ].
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
	"Reserve a lineage to take the place of aLineage, the present one: someGroups are its groups, { number. the names of its machines. the file of its backup in this process's data directory } each; the backup's digest in hexadecimal, as standing gives it, will do for a file that is elsewhere. Only that very backup can be installed later, so I read a file whole first. Nothing changes for the present lineage; a later reservation takes the place of this one, under another number. The very same again orders nothing, unless a home was created since."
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
		self digestOfBackup: each last } ]
]

{ #category : #private }
TesseraRestorer >> digestOfBackup: aString [
	"The digest that aString is, in hexadecimal, or that of the backup in the file which it names."
	(aString size = 96 and: [ aString allSatisfy: [ :each | '0123456789abcdef' includes: each ] ]) ifTrue: [ ^ TesseraTce bytesFromHex: aString ].
	^ (self readBackup: aString) digest
]

{ #category : #private }
TesseraRestorer >> readBackup: aFileName [
	"What the file describes (TesseraBackupRecord), read whole."
	^ (TesseraBackupFile on: self disk at: aFileName) backup description
]

{ #category : #private }
TesseraRestorer >> disk [
	"This process's data directory."
	^ SystemData
]

{ #category : #steps }
TesseraRestorer >> look: aFileName [
	"What the backup in that file is, for the operator who has files and has to choose: read whole, so that one which is damaged is found before anything rests on it. Whether the identity authority has registered it: standing tells the newest sixty-four alone."
	| its what isListed |
	its := self readBackup: aFileName.
	what := self step: #standing argument: nil.
	isListed := (what at: 4) anySatisfy: [ :each | each first = its digest ].
	^ aFileName , ' reads whole: lineage ' , its lineage printString , ', group ' , its group printString , ', through entry ' , its position first printString
		, ', homes ' , (self listOf: (its homes collect: [ :each | each first ])) , '; digest ' , (TesseraTce hexOf: its digest)
		, (isListed ifTrue: [ '; registered' ] ifFalse: [ (what at: 5) > (what at: 4) size ifTrue: [ '; not among the newest ' , (what at: 4) size printString , ' registered ones: reserve:lineage: says whether it is registered' ] ifFalse: [ '; NOT REGISTERED, and no group can begin from it' ] ])
]

{ #category : #steps }
TesseraRestorer >> unreserve: aLineage [
	"The reservation of aLineage is withdrawn before any fence: the present lineage goes on, and a body may be given up again. The number is not used again."
	self step: #unreserve argument: aLineage.
	^ 'lineage ' , aLineage printString , ' is not reserved any more'
]

{ #category : #steps }
TesseraRestorer >> reserveAgain: someGroups lineage: aLineage [
	"reserve:lineage: though the very same is reserved: another lineage takes its place, with an issuer of its own, which the trust root certifies anew. For a next issuer whose key pair was lost, since the root certifies no second key for one lineage."
	| groups answer |
	groups := self groupsFrom: someGroups.
	answer := self step: #reserve argument: { aLineage. groups } key: self newKey.
	^ 'lineage ' , answer first printString , ' is reserved to take the place of lineage ' , aLineage printString
		, (answer last isEmpty ifTrue: [ '; every home is in a backup named' ] ifFalse: [ '; IN NO BACKUP NAMED: homes ' , (self listOf: answer last) , '. They come back only where an old voter is kept that shows them, and are lost otherwise' ])
]

{ #category : #private }
TesseraRestorer >> newKey [
	"For an act that may be ordered again later and mean something then."
	| random |
	random := Random new.
	^ ByteArray withAll: ((1 to: 16) collect: [ :each | (random nextInt: 256) - 1 ])
]

{ #category : #steps }
TesseraRestorer >> keep: aName of: aGroup lineage: aLineage in: aDirectory as: aSymbol [
	"The state of the voter aName of group aGroup of the fenced lineage aLineage is retained in aDirectory, a name directly under this process's data directory. aSymbol says what it is: #itsOwnDisk; #copiedAfterTheWait, a copy made once standing named no lease any more; or #copiedEarlier, a copy made before that. An early copy may lack the last that its voter acknowledged, so it shows what ran and never what did not. Taken for a later one it would have a request that ran answered as one that never did. Which it is, and that nobody has started the node since, is the operator's word: neither can be seen in the files. I read the directory here, and refuse one that does not read whole; what stands in it now is what the reconciliation reads later, or it reads nothing of that voter."
	^ self keep: aName of: aGroup lineage: aLineage on: self disk at: (TesseraGroupRecovery pathIn: aDirectory lineage: aLineage) as: aSymbol
]

{ #category : #private }
TesseraRestorer >> keep: aName of: aGroup lineage: aLineage on: aDisk at: aPath as: aSymbol [
	| what kind row directory voter |
	kind := (1 to: 3) detect: [ :each | (#(#itsOwnDisk #copiedAfterTheWait #copiedEarlier) at: each) == aSymbol ] ifNone: [ 0 ].
	kind = 0 ifTrue: [ ^ TesseraAuthorityRefused new signal: 'say what it is: #itsOwnDisk, #copiedAfterTheWait or #copiedEarlier' ].
	what := self step: #standing argument: nil.
	(what at: 8) > 0 ifTrue: [ ^ TesseraAuthorityRefused new signal: 'a lease of a fenced lineage may last another ' , ((what at: 8) + 999999 // 1000000) printString , ' s: what its voter writes until then would be missing' ].
	row := self rowOf: aName of: aGroup lineage: aLineage in: what.
	directory := TesseraKeptDirectory on: aDisk at: aPath node: row first.
	voter := directory voterOn: (row last at: 3).
	voter isRead ifFalse: [ ^ TesseraAuthorityRefused new signal: aPath , ' does not hold what ' , aName , ' left: ' , (self wordsFor: voter reason) ].
	self step: #keep argument: { aLineage. aGroup. aName utf8Encoded. kind. directory digest } key: self newKey.
	^ aName , ' of group ' , aGroup printString , ' is kept ' , (#('on its own disk' 'as a copy' 'as an early copy, which shows what ran and never what did not. Copy the disk again if it can still be read') at: kind)
		, ': its log from entry ' , (voter base + 1) printString , ' to ' , voter lastIndex printString
]

{ #category : #steps }
TesseraRestorer >> lost: aName of: aGroup lineage: aLineage [
	"The state of the voter aName of group aGroup of the fenced lineage aLineage is not retained: its disk is gone, or it was started again. What it alone could have shown stays unknown. Where it is found after all, keep:of:lineage:in:as: takes the place of this."
	self step: #keep argument: { aLineage. aGroup. aName utf8Encoded. 0. nil } key: self newKey.
	^ aName , ' of group ' , aGroup printString , ' is not kept'
]

{ #category : #steps }
TesseraRestorer >> recover: aGroup from: aFileName reading: someDirectories like: aNode [
	"The new group aGroup begins from what the old voters show beyond its backup (TesseraGroupRecovery). aFileName, the backup's file, and the directories of someDirectories, { the old machine's name -> its node's directory } for each voter that is kept, lie in this process's data directory; aNode is told what the group's nodes are told (TesseraNodeMain), of which I take the homes. It may be asked again, with a voter more, from the file that it named, until a machine of the group has begun; and at any time from an earlier file, with voters that show what it lacks: a file that was lost is written once more then. The voters are those of the lineage that was not read yet; where there are several such, recover:lineage:from:reading:like: names one."
	^ self recover: aGroup lineage: nil from: aFileName reading: someDirectories like: aNode
]

{ #category : #steps }
TesseraRestorer >> recover: aGroup lineage: anOldLineageOrNil from: aFileName reading: someDirectories like: aNode [
	"The same with the voters of that fenced lineage. A lineage may be given up before it had a backup of its own, and the group can then go on from its voters or from those of the lineage before it, not from both: what the others show can only be listed later (settle:lineage:from:reading:like:)."
	^ self recover: aGroup lineage: anOldLineageOrNil from: aFileName reading: someDirectories like: aNode on: self disk trust: connections trust
]

{ #category : #private }
TesseraRestorer >> recover: aGroup lineage: anOldLineageOrNil from: aFileName reading: someDirectories like: aNode on: aDisk trust: aTrust [
	| what recovery old |
	what := self step: #standing argument: nil.
	self checkSaid: aGroup in: what.
	old := anOldLineageOrNil ifNil: [ self sourceOf: aGroup in: what ].
	recovery := TesseraGroupRecovery of: aGroup standing: what disk: aDisk.
	recovery issuedIn: old; from: aFileName reading: someDirectories homes: (self homesOf: aNode trust: aTrust); write.
	self step: #recover argument: { aGroup. what first. recovery state description bytes. old. recovery evidenceOfVoters }.
	^ recovery account
]

{ #category : #private }
TesseraRestorer >> checkSaid: aGroup in: aStanding [
	"What is brought back from one lineage may shut out another, so nothing is read before the deployment has said what became of every voter that the group could go on from; the authority refuses it, too."
	(aStanding at: 11) do: [ :each | (each first = aGroup and: [ (each at: 6) notEmpty ]) ifTrue: [
		^ TesseraAuthorityRefused new signal: 'nobody said yet what became of ' , (self listOf: ((each at: 6) collect: [ :words | words utf8Decoded ])) , ' (keep:of:lineage:in:as: or lost:of:lineage:): what is brought back now may shut it out' ] ]
]

{ #category : #private }
TesseraRestorer >> sourceOf: aGroup in: aStanding [
	"The one lineage from whose kept voters the group can go on, as the authority tells them (TesseraLineages keptSourcesOf:): of those that nobody has read yet, or else of all."
	| kept var unread |
	kept := ((aStanding at: 11) detect: [ :each | each first = aGroup ] ifNone: [ ^ TesseraAuthorityRefused new signal: 'lineage ' , aStanding first printString , ' has no group ' , aGroup printString ]) at: 4.
	kept isEmpty ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no old voter that group ' , aGroup printString , ' could go on from is kept: what it begins from is all there is' ].
	unread := kept reject: [ :each | each last ].
	unread isEmpty ifTrue: [ unread := kept ].
	unread size = 1 ifTrue: [ ^ unread first first ].
	^ TesseraAuthorityRefused new signal: 'voters of the lineages ' , (self listOf: (unread collect: [ :each | each first ])) , ' are kept, and the group can go on from one of them alone: name it (recover:lineage:from:reading:like:). What the others show is only listed later'
]

{ #category : #private }
TesseraRestorer >> homesOf: aNode trust: aTrust [
	"The homes' configurations in the present lineage, as the group's nodes make them."
	^ aNode configurationsFrom: (TesseraNodeMain facts: (self asking: [ :client | client facts ]) judgedBy: aTrust) trust: aTrust
]

{ #category : #steps }
TesseraRestorer >> settle: aGroup from: aFileName reading: someDirectories like: aNode [
	"Once the lineage is in service: each home of the new group aGroup commits what the voters of the lineage that was in service last show about the requests of before (§6.4.4), so that one that never ran is answered so, and no longer as unknown. The same files as for recover:from:reading:like: are read again; aFileName is the one given there, or where a voter was found since, the one that the group began from. What that voter shows of requests that this group does not know is listed then: their changes are missing, and a person decides about each (decided:of:home:because:). I say what stays unknown, and it stays so for good once the body of that lineage is given up."
	^ self settle: aGroup lineage: nil from: aFileName reading: someDirectories like: aNode
]

{ #category : #steps }
TesseraRestorer >> settle: aGroup lineage: aLineageOrNil from: aFileName reading: someDirectories like: aNode [
	"settle:from:reading:like: for the voters of a lineage that ended earlier, and the sessions that it issued: aFileName is the last state that it and the present group have in common; where it is another, I say which one is needed."
	^ self settle: aGroup lineage: aLineageOrNil from: aFileName reading: someDirectories like: aNode on: self disk trust: connections trust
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
	"One home; what it refuses, or that it does not answer, is said, and the next one is asked all the same. What stays unknown is what the home itself says once it has taken everything: it may know more than these voters show, from an earlier time."
	| var doubtful refusals var last ended |
	doubtful := TesseraIdRuns empty.
	refusals := OrderedCollection new.
	last := nil.
	(aRecovery ordersFor: aHome) do: [ :bytes | | result |
		result := [ self order: bytes home: aHome of: aGroup ] on: TesseraAuthorityRefused do: [ :e | e return: { 2. e messageText utf8Encoded } ].
		result first = 1
			ifTrue: [
				doubtful := doubtful union: (TesseraIdRuns fromRuns: (result at: 2)).
				refusals addAll: (result at: 3).
				last := result ]
			ifFalse: [ refusals add: (result at: 2) ] ].
	aStream nextPutAll: 'home '; print: aHome; cr.
	refusals do: [ :each | aStream nextPutAll: '  NOT ALL OF IT WAS TAKEN: '; nextPutAll: each utf8Decoded; cr ].
	last isNil ifFalse: [ self putOpen: (TesseraIdRuns fromRuns: (last at: 5)) doubtful: doubtful discarded: (aRecovery discardedAt: aHome) by: aRecovery isWhole: refusals isEmpty on: aStream ].
	ended := aRecovery endedAt: aHome.
	self putEnded: ended on: aStream.
	(last notNil and: [ (last at: 6) > 0 ]) ifTrue: [ aStream nextPutAll: '  requests that ended after the state that this group began from, and about which this home knows no decision: '; print: (last at: 6); nextPutAll: ' (late:home:)'; cr ]
]

{ #category : #private }
TesseraRestorer >> putOpen: someSessions doubtful: otherSessions discarded: endedSessions by: aRecovery isWhole: aBoolean on: aStream [
	"Under which sessions of before the home still says of an unfamiliar request that its outcome is unknown, and why."
	| own differing ended |
	own := someSessions intersection: aRecovery sessions.
	differing := own intersection: otherSessions.
	ended := (own difference: differing) intersection: endedSessions.
	self
		putRuns: ((own difference: differing) difference: ended) runs titled: '  STILL UNKNOWN, since no old voter that was read shows which of them ran: requests of before under the sessions ' on: aStream;
		putRuns: ended runs titled: '  STILL UNKNOWN, since the old group had closed them or thrown results of theirs away: those under the sessions ' on: aStream;
		putRuns: differing runs titled: '  STILL UNKNOWN, since this home holds other requests under them than the old voters show: those under the sessions ' on: aStream;
		putRuns: (someSessions difference: aRecovery sessions) runs titled: '  STILL UNKNOWN, and issued by another lineage than the one read now (settle:lineage:from:reading:like:): those under the sessions ' on: aStream.
	(aBoolean and: [ someSessions isEmpty ]) ifTrue: [ aStream nextPutAll: '  every request of before is answered as what became of it'; cr ]
]

{ #category : #private }
TesseraRestorer >> putRuns: someRuns titled: aString on: aStream [
	someRuns isEmpty ifTrue: [ ^ self ].
	aStream nextPutAll: aString; nextPutAll: (self wordsForRuns: someRuns); cr
]

{ #category : #private }
TesseraRestorer >> wordsForRuns: someRuns [
	"The first twenty of them."
	| words |
	words := self listOf: ((someRuns asArray copyFrom: 1 to: (someRuns size min: 20)) collect: [ :run | run first = run last ifTrue: [ run first printString ] ifFalse: [ run first printString , ' to ' , run last printString ] ]).
	^ someRuns size > 20 ifTrue: [ words , ' and ' , (someRuns size - 20) printString , ' runs more' ] ifFalse: [ words ]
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
	"The findings of the deployment's list (TesseraHome lateList), one that was decided in one line, and of the others, as the approved formats have it: the key, the old lineage and the revision, what became of it, what it asked for, and the effects that are held. One that was refused changed nothing, and lacks nothing."
	someFindings do: [ :each | each last isNil ifTrue: [ self putOpenFinding: each on: aStream ] ifFalse: [ | late |
		late := TesseraTce decode: each first.
		aStream nextPutAll: '  decided: a request'.
		self putKey: (late at: 2) on: aStream.
		aStream nextPutAll: ', in lineage '; print: (late at: 3); nextPutAll: '; at revision '; print: each last first; nextPutAll: ', for the reason with the digest '; nextPutAll: (TesseraTce hexOf: each last last); cr ] ]
]

{ #category : #private }
TesseraRestorer >> putOpenFinding: each on: aStream [
	"One that nobody has decided about yet."
	| late receipt isRefused |
	late := TesseraTce decode: each first.
	receipt := TesseraTce decode: (each at: 3).
	isRefused := (TesseraTce decode: (each at: 2)) first = 21.
	aStream nextPutAll: (isRefused ifTrue: [ '  refused, and nothing is missing: a request' ] ifFalse: [ '  CARRIED OUT, AND ITS CHANGE IS MISSING: a request' ]).
	self putKey: (late at: 2) on: aStream.
	aStream nextPutAll: ', in lineage '; print: (late at: 3); cr.
	self putWork: (each at: 5) on: aStream.
	isRefused ifFalse: [
		aStream nextPutAll: '    its result: '; nextPutAll: (self textOf: (TesseraTce decode: (each at: 2))); cr.
		(each at: 4) do: [ :effect | aStream nextPutAll: '    AN EFFECT IS HELD HERE AND NOT SENT AGAIN; look for it at the recipient first: '; nextPutAll: (TesseraTce hexOf: effect first); nextPutAll: ', '; nextPutAll: (self textOf: (TesseraTce decode: effect last)); cr ] ].
	aStream nextPutAll: '    its receipt: '; nextPutAll: (self textOf: receipt); cr.
	aStream nextPutAll: '    to decide about it: '; nextPutAll: (TesseraTce hexOf: (TesseraTce encode: (late at: 2))); cr
]

{ #category : #steps }
TesseraRestorer >> late: aGroup home: aHome [
	"The deployment's list: the requests of before that were found to have ended after the group had gone on without them. First those about which nobody has decided, then those that were decided, which stay on it. The home tells what it found, page by page, and the identity authority what was decided, also in an earlier lineage, whose end took the home's note of it along."
	| stream var from var count found |
	from := 1.
	count := 1.
	found := Dictionary new.
	[ from <= count ] whileTrue: [ | result |
		result := self order: (TesseraTce encode: { 0. self newKey. from }) home: aHome of: aGroup.
		result first = 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: (result at: 2) utf8Decoded ].
		count := result at: 7.
		from := (result at: 4) isEmpty ifTrue: [ count + 1 ] ifFalse: [ from + (result at: 4) size ].
		(result at: 4) do: [ :each | found at: (self keyOf: each) put: each ] ].
	stream := WriteStream on: String new.
	self putList: found values asArray decided: (self decisionsAbout: aHome) on: stream.
	^ stream contents
]

{ #category : #private }
TesseraRestorer >> decisionsAbout: aHome [
	"Every decision about a request of aHome that was ordered of the identity authority (TesseraLineages decisionsAbout:from:)."
	| found var from |
	found := OrderedCollection new.
	from := 1.
	[ from isNil ] whileFalse: [ | page |
		page := self step: #decisions argument: { aHome. from }.
		found addAll: page first.
		from := page last ].
	^ found asArray
]

{ #category : #private }
TesseraRestorer >> standingOf: someDecisions [
	"The first decision about each request that its home is known to have carried out, by the KEY's bytes."
	| found |
	found := Dictionary new.
	someDecisions do: [ :each | each last ifTrue: [ found at: each first ifAbsentPut: [ each ] ] ].
	^ found
]

{ #category : #private }
TesseraRestorer >> putList: someFindings decided: someDecisions on: aStream [
	"What a home found (TesseraHome lateList) and what was decided by the authority's record, as one list, each request once. A decision that was ordered and that no home is known to have carried out is none yet: the request stays open, and the order is told with it."
	| standing known |
	standing := self standingOf: someDecisions.
	(someFindings isEmpty and: [ standing isEmpty ]) ifTrue: [ aStream nextPutAll: 'none'; cr. ^ self ].
	known := Dictionary new.
	someFindings do: [ :each | known at: (self keyOf: each) put: each ].
	someFindings do: [ :each | (each last isNil and: [ (standing includesKey: (self keyOf: each)) not ]) ifTrue: [
		self putOpenFinding: each on: aStream.
		self putOrdersAbout: (self keyOf: each) of: someDecisions on: aStream ] ].
	someFindings do: [ :each | each last isNil ifFalse: [
		self putLate: { each } on: aStream.
		(standing includesKey: (self keyOf: each)) ifFalse: [ aStream nextPutAll: '    THE AUTHORITY HAS NOT CONFIRMED IT: a restoration from an older backup would open it again'; cr ] ] ].
	someDecisions do: [ :each | (standing at: each first ifAbsent: [ nil ]) == each ifTrue: [ | its |
		its := known at: each first ifAbsent: [ nil ].
		its isNil
			ifTrue: [ self putDecision: each words: 'the home does not hold the request among its findings' on: aStream ]
			ifFalse: [ its last isNil ifTrue: [ self putDecision: each words: 'the home began from a state before that, and decidedAsBefore:of:home: gives it the decision' on: aStream ] ] ] ]
]

{ #category : #private }
TesseraRestorer >> putOrdersAbout: someKeyBytes of: someDecisions on: aStream [
	"Decisions about an open finding that were ordered, each reason once; that their home carried one out is not known."
	| told |
	told := Set new.
	someDecisions do: [ :each | (each first = someKeyBytes and: [ (told includes: (each at: 4)) not ]) ifTrue: [
		told add: (each at: 4).
		aStream nextPutAll: '    a decision was ordered by '; nextPutAll: (each at: 2) utf8Decoded; nextPutAll: ' in lineage '; print: (each at: 3); nextPutAll: ', for the reason with the digest '; nextPutAll: (TesseraTce hexOf: (each at: 4)); nextPutAll: ', AND NO HOME HAS CONFIRMED IT'; cr ] ]
]

{ #category : #private }
TesseraRestorer >> keyOf: aFinding [
	"The bytes of the KEY that a finding of a home is about."
	^ TesseraTce encode: ((TesseraTce decode: aFinding first) at: 2)
]

{ #category : #private }
TesseraRestorer >> putDecision: aRow words: aText on: aStream [
	aStream nextPutAll: '  decided: a request'.
	self putKey: (TesseraTce decode: aRow first) on: aStream.
	aStream nextPutAll: '; by '; nextPutAll: (aRow at: 2) utf8Decoded; nextPutAll: ' in lineage '; print: (aRow at: 3); nextPutAll: ', for the reason with the digest '; nextPutAll: (TesseraTce hexOf: (aRow at: 4)); nextPutAll: '; '; nextPutAll: aText; cr.
	aStream nextPutAll: '    its key: '; nextPutAll: (TesseraTce hexOf: aRow first); cr
]

{ #category : #steps }
TesseraRestorer >> decidedAsBefore: aKeyInHex of: aGroup home: aHome [
	"Give aHome, which began from a state before it, the decision about that request which stands at the identity authority."
	| key its |
	key := TesseraTce bytesFromHex: aKeyInHex.
	its := (self standingOf: (self decisionsAbout: aHome)) at: key ifAbsent: [ ^ TesseraAuthorityRefused new signal: 'no decision about that request stands' ].
	^ self decide: key as: (its at: 4) of: aGroup home: aHome
]

{ #category : #steps }
TesseraRestorer >> decided: aKeyInHex of: aGroup home: aHome because: aText [
	"A person has decided about that finding, by a right of its own, and not one who had a part in the restoration (TesseraAuthority restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder:): whether the work is done again as a new request, and that its effects are not sent from here. It stays on the list, marked as decided; its answer stays what it is. aText is for the deployment's own books; its digest stands in the home's log."
	^ self decide: (TesseraTce bytesFromHex: aKeyInHex) as: (TesseraSha384 digestOf: aText utf8Encoded) of: aGroup home: aHome
]

{ #category : #private }
TesseraRestorer >> decide: someKeyBytes as: aDigest of: aGroup home: aHome [
	| result |
	result := self order: (TesseraTce encode: { 2. someKeyBytes. aDigest }) home: aHome of: aGroup.
	result first = 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: (result at: 2) utf8Decoded ].
	^ 'decided; still open: ' , (result at: 6) printString
]

{ #category : #private }
TesseraRestorer >> order: someBytes home: aHome of: aGroup [
	"order:home:of:within: two minutes."
	^ self order: someBytes home: aHome of: aGroup within: 120000
]

{ #category : #private }
TesseraRestorer >> order: someBytes home: aHome of: aGroup within: someMillis [
	"The result of aHome for the order (TesseraHome carryOut:), asked for until the node that leads the group has brought it, or that time is over. It is ordered anew each time that I am asked."
	| deadline key |
	deadline := SystemClock monotonicMillis + someMillis.
	key := self newKey.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		(self step: #settle argument: { aGroup. aHome. someBytes. key } key: key) ifNotNil: [ :bytes | ^ TesseraTce decode: bytes ].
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
	"What the voters of aLineage, a fenced one, retained counts as not kept from now on, for good. I ask the homes first of which the identity authority does not know that they know what became of every request which those voters may show, for which the right to give up a body is enough. What they say passes the authority, and it judges: it refuses where one of them could still learn something, and while a backup that may be restored is not known to hold what was settled, unless the deployment's policy does not wait for backups (TesseraAuthority giveUpBodyOf:caller:key:). standing says beforehand what it would."
	(self homesToAskAbout: aLineage in: (self step: #standing argument: nil)) do: [ :each | | result |
		result := self order: (TesseraTce encode: { 0. #[]. 1000000000 }) home: each last of: each first.
		result first = 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: (result at: 2) utf8Decoded ] ].
	^ self surrender: aLineage unasked: false
]

{ #category : #private }
TesseraRestorer >> homesToAskAbout: aLineage in: aStanding [
	"{ group. home } each (TesseraLineages homesOpenIn:)."
	(aStanding at: 17) do: [ :each | each first = aLineage ifTrue: [ ^ each at: 2 ] ].
	^ #()
]

{ #category : #steps }
TesseraRestorer >> giveUpUnaskedTheBodyOf: aLineage [
	"giveUpBodyOf: whatever the homes do not know yet, which stays unknown for good, and whatever a backup may lack. I say what of both there is, and so ask the homes that did not say what they know, a minute at most for all of them: whatever they answer, and where none does, the body is given up."
	| deadline |
	deadline := SystemClock monotonicMillis + 60000.
	(self homesToAskAbout: aLineage in: (self step: #standing argument: nil)) do: [ :each |
		[ self order: (TesseraTce encode: { 0. #[]. 1000000000 }) home: each last of: each first within: deadline - SystemClock monotonicMillis ] on: TesseraAuthorityRefused do: [ :e | e return: nil ] ].
	^ self surrender: aLineage unasked: true
]

{ #category : #private }
TesseraRestorer >> surrender: aLineage unasked: aBoolean [
	| left homes lost |
	left := self step: #surrender argument: { aLineage. aBoolean }.
	homes := left at: 2.
	lost := left at: 3.
	^ 'the body of lineage ' , aLineage printString , ' is given up'
		, (homes isEmpty ifTrue: [ '' ] ifFalse: [ '; not every home had said that it knows what became of ' , (TesseraLineages wordsForRequestsThrough: aLineage) , ' (missing: ' , (self listOf: homes) , '), and what is unknown there stays so for good' ])
		, (lost isEmpty ifTrue: [ '' ] ifFalse: [ '; a later lineage began without the homes ' , (self listOf: lost) , ', and what they had cannot be brought back from there any more' ])
		, (left last = 0 ifTrue: [ '' ] ifFalse: [ '; what became of ' , (TesseraLineages wordsForRequestsThrough: aLineage) , ' is not known to be in ' , left last printString , ' of the backups that may still be restored, and a group that began from one of them could not find it out any more: ' , (TesseraLineages wordsForBackups: (left at: 4) of: left last) ])
]

{ #category : #steps }
TesseraRestorer >> destroyed: aDigestInHex [
	"The backup of that digest was destroyed: no lineage starts from it any more."
	self step: #destroy argument: (TesseraTce bytesFromHex: aDigestInHex).
	^ 'the backup ' , aDigestInHex , ' counts as destroyed'
]

{ #category : #steps }
TesseraRestorer >> destroyedAllThatIsReplacedBy: aFileName [
	"Every backup that the one in that file of this process's data directory can stand in for was destroyed: each earlier state of its history that holds no home which it lacks. What the nodes deleted of their own is among them, which they tell nobody. None of them can be restored after this, so the file is read whole first. I say how many others there are."
	| its var answer var count |
	its := self readBackup: aFileName.
	count := 0.
	[ answer := self step: #destroyOlder argument: its digest key: self newKey.
		count := count + answer first.
		(answer at: 2) > 0 ] whileTrue.
	^ count printString , (count = 1 ifTrue: [ ' older backup counts' ] ifFalse: [ ' older backups count' ]) , ' as destroyed, and ' , aFileName , ' stands in for ' , (count = 1 ifTrue: [ 'it' ] ifFalse: [ 'them' ])
		, (answer last = 0 ifTrue: [ '' ] ifFalse: [ '. It cannot stand in for ' , answer last printString , ' other' , (answer last = 1 ifTrue: [ '' ] ifFalse: [ 's' ]) , ', which hold something that it lacks or are newer: standing tells them, and destroyed: says it of one' ])
]
