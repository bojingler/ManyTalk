"I find out for one group how far its fenced lineage's log can be brought back, and what that settles about its requests (TESSERA §6.4.3, step 5; §6.4.4; TM9's slice 9e2). I am given the backup that the new group was to begin from, the judgement of what the old voters left (TesseraVerdicts), all of it read once no old lease could be in force any more, the lineage and the group that they are voters of, and the configurations of the group's homes there. Where the evidence does not fit together, or shows a home that I was not given, I conclude nothing (TesseraEvidenceConflict).

recovered is the group's state at the last entry that I can reach, as a TesseraBackup without entries. I start from an image, the backup or the checkpoints of an old voter that go further, and apply every entry after it that is shown committed (TesseraBackupLog). So the new group begins with one state, made in one place; the identity authority names it in the backup's place before any machine has installed one (TesseraAuthority recoverGroup:in:from:caller:key:), and no machine replays anything of its own.

reportOn:issuedIn:from:through:evidence:since: is what the restored home may commit about old sessions (TesseraHome reconcileBy:). A session is settled where every key that the logs carry under it is shown completed or not admitted, the state that I recovered holds every one that completed, and the voters that could not be read leave no room for another. Everything else stays unknown.

I am a plain object without actor, clock or wire."
Class {
	#name : #TesseraReconciliation,
	#superclass : #IdentityObject,
	#instVars : [ 'backup', 'verdicts', 'origin', 'configurations', 'homes', 'recovered', 'ended', 'limit' ],
	#category : 'Tessera-Recovery'
}

{ #category : #'instance creation' }
TesseraReconciliation class >> of: aBackup verdicts: someVerdicts lineage: aLineage group: aGroup configurations: someConfigurations [
	"someVerdicts judge the voters of group aGroup of lineage aLineage: the group that aBackup was made of, or one that began from it, where a lineage is given up before a backup of its own was made (TesseraVerdicts class of:mechanism:beganAt:). TesseraEvidenceConflict where aBackup and the voters contradict each other, and where someConfigurations leave out a home that they show."
	^ self of: aBackup verdicts: someVerdicts lineage: aLineage group: aGroup configurations: someConfigurations through: nil
]

{ #category : #'instance creation' }
TesseraReconciliation class >> of: aBackup verdicts: someVerdicts lineage: aLineage group: aGroup configurations: someConfigurations through: anIndexOrNil [
	"The same through anIndexOrNil and no further, though more is shown: the state that an earlier reconciliation brought back, whose file was lost, is made again so, byte for byte."
	^ self new setBackup: aBackup verdicts: someVerdicts origin: { aLineage. aGroup } configurations: someConfigurations asArray through: anIndexOrNil
]

{ #category : #initialization }
TesseraReconciliation >> setBackup: aBackup verdicts: someVerdicts origin: aPair configurations: someConfigurations through: anIndexOrNil [
	limit := anIndexOrNil.
	backup := aBackup.
	verdicts := (someVerdicts withWitness: aBackup description position) inLineage: aPair first timelines: (self timelinesOf: someConfigurations).
	origin := (verdicts voters anySatisfy: [ :each | each isRead ]) ifTrue: [ aPair ] ifFalse: [ { aBackup description lineage. aBackup description group } ].
	configurations := someConfigurations.
	homes := Dictionary new.
	self checkBackup.
	self checkCopies.
	self recover
]

{ #category : #checking }
TesseraReconciliation >> checkBackup [
	"What the backup holds was committed when it was made. Its last entry is evidence for the judgement of the voters (TesseraVerdicts withWitness:), which refuses voters that cannot have held it. Where they show another term at an entry before it, the two do not belong together either, and nothing is concluded from any of it."
	(backup entries collect: [ :each | TesseraBackup entryFrom: each ]) do: [ :entry | | shown |
		shown := verdicts committedTermAt: entry index.
		(shown isNil or: [ shown = entry term ]) ifFalse: [
			^ TesseraEvidenceConflict new signal: 'the backup holds entry ' , entry index printString , ' of term ' , entry term printString , ', and the voters show one of term ' , shown printString , ' committed there' ] ]
]

{ #category : #private }
TesseraReconciliation >> timelinesOf: someConfigurations [
	| found |
	found := Dictionary new.
	someConfigurations do: [ :each | found at: each home put: each timeline ].
	^ found
]

{ #category : #checking }
TesseraReconciliation >> checkCopies [
	"What a home's checkpoints tell fits together, the voters' and the backup's, with the backup's entries (TesseraVerdicts checkCopiesOf:with:entries:)."
	| found entries |
	found := Set new.
	verdicts voters do: [ :voter | voter copies do: [ :copy | found add: copy first ] ].
	self checkHomes: found asArray.
	entries := backup entries collect: [ :each | TesseraBackup entryFrom: each ].
	found do: [ :home |
		verdicts checkCopiesOf: home with: ((backup copies select: [ :copy | copy first = home ]) collect: [ :copy | { copy at: 2. copy last } ]) entries: entries ]
]

{ #category : #accessing }
TesseraReconciliation >> recovered [
	"The group's state at the last entry that can be reached, a TesseraBackup of the old lineage."
	^ recovered
]

{ #category : #accessing }
TesseraReconciliation >> verdicts [
	"The judgement of the old voters, with the backup's end among what is shown committed."
	^ verdicts
]

{ #category : #testing }
TesseraReconciliation >> isWhole [
	"Whether recovered reaches the last entry that is shown committed."
	^ recovered description position first >= verdicts committedThrough
]

{ #category : #recovering }
TesseraReconciliation >> recover [
	"Replay from the image that reaches furthest, the backup where another reaches no further."
	| best entries position content rows |
	best := self images inject: nil into: [ :found :each | (found isNil or: [ (self reachOf: each) > (self reachOf: found) ]) ifTrue: [ each ] ifFalse: [ found ] ].
	position := { self reachOf: best. self termAt: (self reachOf: best) of: best }.
	entries := ((best first + 1 to: position first) collect: [ :i | self entryAt: i ]) asArray.
	self replay: entries on: best last through: position first.
	content := ((homes keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | { each. position first. (homes at: each) checkpointBytes } ]) asArray.
	rows := (content collect: [ :each | | fields |
		fields := TesseraTce decode: each last.
		{ each first. (self configurationOf: each first) timeline. position first. fields at: 5. TesseraSha384 digestOf: each last } ]) asArray.
	recovered := TesseraBackup
		with: (TesseraBackupRecord
			suite: backup description suiteNumber
			profile: TesseraProfile channelProfile
			deployment: backup description deployment
			lineage: origin first
			group: origin last
			base: position
			position: position
			homes: rows
			entriesDigest: (TesseraSha384 digestOf: (TesseraTce encode: #())))
		copies: content
		entries: #()
]

{ #category : #recovering }
TesseraReconciliation >> replay: someEntries on: someCopies through: anIndex [
	"homes, from someCopies and every entry of someEntries, through anIndex. The entries of each log are applied under that log's name, which what they enqueue carries: of a group that began from a backup some may be of the group that the backup was made of. A home that has none of either was never opened."
	| var copies |
	self checkHomes: ((someCopies collect: [ :each | each first ]) asArray , (someEntries collect: [ :each | each home ]) asArray).
	copies := someCopies.
	(self partsOf: someEntries) do: [ :part | | through |
		through := part isEmpty ifTrue: [ anIndex ] ifFalse: [ part last index ].
		homes := Dictionary new.
		configurations do: [ :each | | home |
			home := TesseraHome newActorBehaviour: {
				part isEmpty ifTrue: [ each ] ifFalse: [ each inGroup: part first group ].
				TesseraBackupLog copies: copies entries: part position: through }.
			(home applyThrough: through) = through ifFalse: [ ^ TesseraEvidenceConflict new signal: 'an entry shown committed does not apply to home ' , each home printString ].
			home revision > 0 ifTrue: [ homes at: each home put: home ] ].
		copies := (homes keys asArray collect: [ :each | { each. through. (homes at: each) checkpointBytes } ]) asArray ]
]

{ #category : #recovering }
TesseraReconciliation >> partsOf: someEntries [
	"someEntries, parted where the log's name changes; one empty part where there are none."
	| parts |
	parts := OrderedCollection with: OrderedCollection new.
	someEntries do: [ :each |
		(parts last notEmpty and: [ parts last last group ~= each group ]) ifTrue: [ parts add: OrderedCollection new ].
		parts last add: each ].
	^ (parts collect: [ :each | each asArray ]) asArray
]

{ #category : #checking }
TesseraReconciliation >> checkHomes: someHomes [
	"Every home that the evidence shows is one that I was given the configuration of. One left out would be missing in the state, and its requests be taken for ones that never ran."
	someHomes do: [ :home |
		(configurations anySatisfy: [ :each | each home = home ]) ifFalse: [
			^ TesseraEvidenceConflict new signal: 'home ' , home printString , ' stands in the evidence, and not among the homes to be recovered' ] ]
]

{ #category : #recovering }
TesseraReconciliation >> images [
	"{ the index that an image begins after. its last cut. the voter, or nil. its copies, { home. cut. content } each }: the backup's, and those of every voter that was read. A voter's log begins after its base, and its checkpoints hold every home that has an entry before that. No image is a voter that holds a checkpoint of another timeline than a home's: that is no state of the home."
	| found |
	found := OrderedCollection new.
	found add: { backup description base first. (backup copies inject: 0 into: [ :high :each | high max: (each at: 2) ]). nil. backup copies }.
	verdicts voters do: [ :voter |
		(voter isRead and: [ configurations noneSatisfy: [ :each | (verdicts keysOf: each home) isForeignAt: voter node ] ]) ifTrue: [ found add: {
			voter base.
			voter copies inject: voter base into: [ :high :each | high max: (each at: 2) ].
			voter.
			(voter copies collect: [ :each | { each first. each at: 2. each last } ]) asArray } ] ].
	^ found asArray
]

{ #category : #recovering }
TesseraReconciliation >> reachOf: anImage [
	"The last index through which every entry after the image is at hand, or -1 where that is before the image's last cut: its homes would not all be of one position."
	| var index |
	index := anImage first.
	[ (limit isNil or: [ index < limit ]) and: [ (self entryAt: index + 1) notNil ] ] whileTrue: [ index := index + 1 ].
	^ (index >= (anImage at: 2) and: [ limit isNil or: [ index <= limit ] ]) ifTrue: [ index ] ifFalse: [ -1 ]
]

{ #category : #recovering }
TesseraReconciliation >> entryAt: anIndex [
	"The committed entry at anIndex, from the voters or from the backup, or nil."
	| start |
	(verdicts committedEntryAt: anIndex) ifNotNil: [ :entry | ^ entry ].
	start := backup description base first.
	^ (anIndex between: start + 1 and: start + backup entries size) ifTrue: [ TesseraBackup entryFrom: (backup entries at: anIndex - start) ] ifFalse: [ nil ]
]

{ #category : #recovering }
TesseraReconciliation >> termAt: anIndex of: anImage [
	"The term of the entry at anIndex, at which anImage's replay ends."
	anIndex > anImage first ifTrue: [ ^ (self entryAt: anIndex) term ].
	^ (anImage at: 3) isNil ifTrue: [ backup description base last ] ifFalse: [ (anImage at: 3) termAt: anIndex ]
]

{ #category : #recovering }
TesseraReconciliation >> configurationOf: aHome [
	^ configurations detect: [ :each | each home = aHome ]
]

{ #category : #settling }
TesseraReconciliation >> settledRunsOf: aHome from: low through: high [
	"The runs of sessions from low to high, those that the old lineage issued, whose table in the recovered state of aHome is complete, { low. high } each: all but the open ones, and none where that state holds no such home. Where recovered is not whole, also without those of which the voters show a completed key or a compaction that the state lacks."
	| open keys home var unsettled |
	open := verdicts openSessionsOf: aHome.
	home := homes at: aHome ifAbsent: [ nil ].
	(open isNil or: [ home isNil ]) ifTrue: [ ^ #() asArray ].
	keys := verdicts keysOf: aHome.
	unsettled := TesseraIdRuns fromRuns: (open collect: [ :each | { each. each } ]).
	self isWhole ifFalse: [
		(keys completed reject: [ :digest | home records: digest ]) do: [ :digest | unsettled := unsettled union: (TesseraIdRuns from: (keys sessionOf: digest) to: (keys sessionOf: digest)) ].
		keys carried do: [ :each |
			((verdicts verdictOnDigest: each first session: each last in: keys) = #completed and: [ (home records: each first) not ])
				ifTrue: [ unsettled := unsettled union: (TesseraIdRuns from: each last to: each last) ] ].
		unsettled := unsettled union: (keys retiredSessions difference: home retiredRuns) ].
	^ ((TesseraIdRuns from: low to: high) difference: unsettled) runs
]

{ #category : #settling }
TesseraReconciliation >> provedKeysOf: aHome [
	"The KEYs, as bytes, that are shown never admitted under a session that stays open: what settles the key alone."
	| open keys |
	open := verdicts openSessionsOf: aHome.
	open isNil ifTrue: [ ^ #() asArray ].
	keys := verdicts keysOf: aHome.
	^ ((keys carried select: [ :each | (open includes: each last) and: [ (verdicts verdictOnDigest: each first session: each last in: keys) = #notAdmitted ] ])
		collect: [ :each | keys keyBytesOf: each first ]) asArray
]

{ #category : #settling }
TesseraReconciliation >> reportOn: aHome issuedIn: aLineage from: low through: high evidence: aDigest since: anInstalledBackupOrNil [
	"What the restored aHome commits of me (TesseraHome reconcileBy:): { aLineage, which issued the sessions from low to high. the settled runs. the KEYs proved never admitted. aDigest. the completions that it lacks. the keys of every settled session (tablesOf:in:) }. nil says that the group began with what I recovered, so that it lacks none; otherwise the group began with anInstalledBackupOrNil and has gone on since, and what I show beyond that can only be told of its key (latesOf:since:from:through:)."
	| settled runs |
	settled := self settledRunsOf: aHome from: low through: high.
	runs := anInstalledBackupOrNil isNil ifTrue: [ settled ] ifFalse: [ self runs: settled of: aHome since: anInstalledBackupOrNil ].
	^ { aLineage.
	runs.
	self provedKeysOf: aHome.
	aDigest.
	anInstalledBackupOrNil isNil ifTrue: [ #() asArray ] ifFalse: [ self latesOf: aHome since: anInstalledBackupOrNil from: low through: high ].
	self tablesOf: aHome in: runs }
]

{ #category : #settling }
TesseraReconciliation >> tablesOf: aHome in: someRuns [
	"{ session. what stands for the keys that the recovered state holds under it } of every session of someRuns that has any (TesseraHome class tableDigestOf:). By them the home sees whether its own table is the one that I call complete."
	| content runs |
	content := self contentOf: aHome in: recovered.
	content isNil ifTrue: [ ^ #() asArray ].
	runs := TesseraIdRuns fromRuns: someRuns.
	^ ((content at: 20) select: [ :each | runs includes: each first ]) collect: [ :each | { each first. TesseraHome tableDigestOf: each last } ]
]

{ #category : #late }
TesseraReconciliation >> latesOf: aHome since: aBackup from: low through: high [
	"Every completion of aHome in the state that I recovered and not in aBackup, from which the group began, whose session is one from low to high, those of the lineage that the report is about: a home that was restored before may hold findings about an earlier one, whose own voters tell of them. { KEY as bytes. the binding's digest. the outcome. the receipt. the effects not resolved yet, { effect ID. outbox item } each. the binding's bytes, or nil } (TesseraHome recordLate:issuedIn:evidence:)."
	| content known items keys |
	content := self contentOf: aHome in: recovered.
	content isNil ifTrue: [ ^ #() asArray ].
	known := self keysIn: (self contentOf: aHome in: aBackup).
	keys := verdicts keysOf: aHome.
	items := Dictionary new.
	(content at: 13) do: [ :each | items at: each first put: (each at: 3) ].
	^ (((content at: 11) select: [ :each | (known includes: each first) not and: [ (((TesseraTce decode: (each at: 5)) at: 2) at: 5) between: low and: high ] ]) collect: [ :each | | receipt |
		receipt := TesseraTce decode: (each at: 5).
		{ TesseraTce encode: (receipt at: 2).
		each at: 2.
		TesseraHomeEntries bytesOf: (each at: 3).
		each at: 5.
		((receipt last collect: [ :effect | effect last ]) select: [ :id | items includesKey: id ]) collect: [ :id | { id. items at: id } ].
		self bindingOf: each first in: keys } ]) asArray
]

{ #category : #late }
TesseraReconciliation >> bindingOf: aKeyDigest in: someKeys [
	"The binding with which the key was committed, as bytes, so that the work can be repeated, or nil: a checkpoint keeps its digest alone, and only the log's entry has it whole."
	(someKeys positionsOf: aKeyDigest) do: [ :position | | entry |
		entry := self entryAt: position first.
		(entry notNil and: [ entry term = (position at: 2) ]) ifTrue: [ ^ TesseraTce encode: ((TesseraTce decode: entry payload) at: 3) ] ].
	^ nil
]

{ #category : #late }
TesseraReconciliation >> endedOf: aHome since: aBackup from: low through: high [
	"What a group that began from aBackup lacks of aHome and no finding can tell it, for the deployment to hear: { the requests that ended after aBackup and whose results the old group had discarded since (T_retire), { session. KEY as bytes or nil. the binding's bytes or nil } each, those that some log still has the entry of with both. the runs of sessions compacted since, whose keys nobody has any more }. Whether each was carried out or refused, their results alone said."
	| content before known keys session |
	content := self contentOf: aHome in: recovered.
	content isNil ifTrue: [ ^ { #() asArray. #() asArray } ].
	before := self contentOf: aHome in: aBackup.
	known := self keysIn: before.
	keys := verdicts keysOf: aHome.
	session := Dictionary new.
	(content at: 20) do: [ :each | each last do: [ :digest | session at: digest put: each first ] ].
	^ {
		(((content at: 17) collect: [ :each | each first ]) select: [ :digest | (known includes: digest) not and: [ (session at: digest ifAbsent: [ 0 ]) between: low and: high ] ]) collect: [ :digest |
			(keys carries: digest)
				ifTrue: [ { session at: digest. keys keyBytesOf: digest. self bindingOf: digest in: keys } ]
				ifFalse: [ { session at: digest. nil. nil } ] ].
		(((self retiredIn: content) difference: (self retiredIn: before)) intersection: (TesseraIdRuns from: low to: high)) runs }
]

{ #category : #late }
TesseraReconciliation >> runs: someRuns of: aHome since: aBackup [
	"someRuns, settled in the state that I recovered, without the sessions of which it shows something that no finding can tell a group that began from aBackup: a key whose result was discarded since, or a compaction."
	| content before discarded var left |
	content := self contentOf: aHome in: recovered.
	content isNil ifTrue: [ ^ someRuns ].
	before := self contentOf: aHome in: aBackup.
	discarded := (((content at: 17) collect: [ :each | each first ]) reject: [ :each | (self keysIn: before) includes: each ]) asSet.
	left := TesseraIdRuns fromRuns: someRuns.
	((content at: 20) select: [ :each | each last anySatisfy: [ :digest | discarded includes: digest ] ]) do: [ :each |
		left := left difference: (TesseraIdRuns from: each first to: each first) ].
	^ (left difference: ((self retiredIn: content) difference: (self retiredIn: before))) runs
]

{ #category : #late }
TesseraReconciliation >> contentOf: aHome in: aBackup [
	"The checkpoint content of aHome as of aBackup's end, or nil where it holds no such home."
	| copy |
	copy := (self copiesAtTheEndOf: aBackup) detect: [ :each | each first = aHome ] ifNone: [ ^ nil ].
	^ TesseraTce decode: copy last
]

{ #category : #private }
TesseraReconciliation >> copiesAtTheEndOf: aBackup [
	"Its copies, with the entries after them applied: what a running node backs up was cut before the backup's end, and a request that stands in those entries is one that the group began with. Kept, since a report asks several times."
	aBackup entries isEmpty ifTrue: [ ^ aBackup copies ].
	(ended notNil and: [ ended first == aBackup ]) ifFalse: [ ended := { aBackup. aBackup copiesAtMyEndFor: configurations } ].
	^ ended last
]

{ #category : #late }
TesseraReconciliation >> keysIn: aContentOrNil [
	"The digests of the keys that a checkpoint's content holds a completion of, or what is left of one."
	aContentOrNil isNil ifTrue: [ ^ Set new ].
	^ (((aContentOrNil at: 11) , (aContentOrNil at: 17)) collect: [ :each | each first ]) asSet
]

{ #category : #late }
TesseraReconciliation >> retiredIn: aContentOrNil [
	"The sessions that a checkpoint's content shows compacted."
	aContentOrNil isNil ifTrue: [ ^ TesseraIdRuns empty ].
	^ (TesseraIdRuns fromRuns: ((aContentOrNil at: 21) collect: [ :each | { each first. each first } ])) union: (TesseraIdRuns fromRuns: (aContentOrNil at: 28))
]
