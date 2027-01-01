"I am what the identity authority records of a deployment's recovery lineages and of its registered backups (TESSERA §6.4.3, §6.4.4, §6.5.5; TM9's slice 9a2), and the rules by which one lineage takes the place of another. I judge and remember; the authority checks who asks, makes my records durable before it applies them, signs, and gives out sessions and leases. Replaying the records with apply: rebuilds me.

One lineage is current: the one in which sessions and leases are given out. A restoration goes in steps, each a record: a backup registered when it is made [120, reading, machine, lineage, group, digest, position, homes], and destroyed [121, reading, caller, key, lineage, group, digest], as a backup may be said to be that the current lineage was to begin from; a new lineage reserved, with the backup that each of its groups starts from [122, reading, caller, key, new lineage, lineage it replaces, mechanisms, serving epoch, groups, leaseMillis], a later reservation taking the place of the standing one, or a withdrawal before any fence [130, reading, caller, key, new lineage], after which the number stays spent; the current lineage fenced for it [123, reading, caller, key, lineage, serving epoch, S_fence, successor], which cannot be taken back; a machine's empty storage confirmed for its place in a new group, once [126, reading, machine, storage, new lineage, new group, digest]; the baseline declared, with the places accepted as empty [124, reading, caller, key, lineage, places]; and the body of a fenced lineage given up [125, reading, caller, key, lineage, whether unasked, the homes that had not said that they know everything, those that no group serves, the first backups not known to hold what was settled, how many there are], which cannot be taken back either. Between the fence and the first confirmation the state that a reconciliation recovered for a new group may take the place of its backup [127, reading, caller, key, new lineage, new group, digest, position, homes, the lineage and the group that it is a state of, the fenced lineage whose voters were read]; it is recorded too where they showed no more than the backup, since no machine begins before a kept voter that the group could go on from was read (obstacleFor:). Before that the deployment says of each such voter whether its state is retained, in place (1), as a copy (2) or as a copy made early (3), the three only once no lease of its lineage can be in force any more, or not (0) [128, reading, caller, key, lineage, group, machine, kind, storage, digest], as often as that changes, until the body is given up (keptOf:). Once the current lineage is in service, a home may be given an order that changes what it says of the requests of before [129, reading, caller, key, lineage, group, home, kind, the KEY it is about or nil, the digest of its evidence, the digest of the order, whether one person holds both rights by the deployment's declaration and used them so]: kind 1, what a reconciliation settles, kind 2, that a person decided about a lost change (orders), each under every request key that it came with; and that the home carried a decision out, [131, reading, lineage, group, home, the digest of the order], from which on it stands. What a home says of the requests of a fenced lineage, that nothing of them is open any more, is recorded with the index through which it had applied its group's log then, [133, reading, lineage, group, home, fenced lineage, index], once (settlementsAt:in:open:through:at:). By that I tell which backups hold what was settled (doesBackup:showSettled:), and by the deployment's policy, [132, reading, 1 or 2], stated anew as often as it changes, whether the others hold back the body of that lineage (retention; finding 53, T109). I know who had a part in each restoration (restored:since:), since none of them decides about what it lost. A fence is kept for the life of the deployment, and nothing drops one.

A place is a voter of a group, { group. machine }. It is taken while its machine has shown, a minute ago at most, that it runs on the storage confirmed for it (isShown:at:); that alone is kept in memory only, so that after a start of the authority each voter shows it again.

The acts of an operator are keyed requests of a caller (§6.3): the repeat of one changes nothing and is answered as the first was, and a key that named another act is refused."
Class {
	#name : #TesseraLineages,
	#superclass : #IdentityObject,
	#instVars : [ 'lineages', 'current', 'reserved', 'nextNumber', 'backups', 'storages', 'shown', 'acts', 'kept', 'examined', 'orders', 'confirmed', 'decisions', 'restorers', 'retention', 'settled', 'born', 'surrendered' ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraLineages class >> beginningWith: aLineage [
	"The lineages of a deployment whose genesis made aLineage."
	^ self new setFirst: aLineage
]

{ #category : #initialization }
TesseraLineages >> setFirst: aLineage [
	lineages := Dictionary new.
	lineages at: aLineage number put: aLineage.
	current := aLineage number.
	reserved := nil.
	nextNumber := aLineage number + 1.
	backups := Dictionary new.
	storages := Dictionary new.
	shown := Dictionary new.
	acts := Dictionary new.
	kept := Dictionary new.
	examined := Set new.
	orders := OrderedCollection new.
	confirmed := Set new.
	decisions := Dictionary new.
	restorers := Dictionary new.
	retention := #whileABackupNeedsThem.
	settled := Dictionary new.
	born := Dictionary new.
	surrendered := Dictionary new
]

{ #category : #accessing }
TesseraLineages >> at: aNumber [
	"The lineage of that number, a reserved one among them; TesseraAuthorityRefused where there is none."
	^ lineages at: aNumber ifAbsent: [ self refuse: 'no lineage ' , aNumber printString ]
]

{ #category : #accessing }
TesseraLineages >> current [
	"The lineage in which sessions and leases are given out."
	^ lineages at: current
]

{ #category : #accessing }
TesseraLineages >> reserved [
	"The number of the lineage reserved to take the current one's place, or nil."
	^ reserved
]

{ #category : #accessing }
TesseraLineages >> fenced [
	"The fenced lineages, ascending."
	^ ((lineages keys select: [ :each | (lineages at: each) isFenced ]) asArray sorted: [ :a :b | a <= b ]) collect: [ :each | lineages at: each ]
]

{ #category : #accessing }
TesseraLineages >> fences [
	"[lineage, servingEpoch, S_fence] of each fenced lineage, ascending: what a statement of type 4 lists."
	^ (self fenced collect: [ :each | { each number. each epoch. each fence } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #accessing }
TesseraLineages >> lineageOfSession: aSession [
	"The number of the lineage that issued aSession, an ID issued: session IDs only rise, so it is the first whose fence is not below it, and the current one where there is none (§6.4.4, 'Restoring more than once'). Of two with one fence the first issued it, since the second issued nothing."
	self fenced do: [ :each | each fence >= aSession ifTrue: [ ^ each number ] ].
	^ current
]

{ #category : #accessing }
TesseraLineages >> activationAt [
	"The reading before which nothing of the current lineage is activated, since a lease of a fenced one may still be in force (§6.4.3, 'Timing rules'); 0 where none was given."
	^ self fenced inject: 0 into: [ :latest :each | each guardEndsAt isNil ifTrue: [ latest ] ifFalse: [ latest max: each guardEndsAt ] ]
]

{ #category : #backups }
TesseraLineages >> backupOf: aDigest [
	"{ machine. lineage. group. position. its homes, { home. timeline } each. whether it is destroyed } of the backup registered with that digest, or nil."
	^ backups at: aDigest ifAbsent: [ nil ]
]

{ #category : #backups }
TesseraLineages >> registrationOf: aBackup by: aMachineId at: aReading [
	"The record that registers aBackup (TesseraBackupRecord), whose description a replica on that machine signed, or nil where it is registered; TesseraAuthorityRefused for a lineage that I do not know or that was never begun, for a machine that is no voter of its group, for one whose body is given up, and for a backup that was destroyed (§6.5.5; the approved formats, 2)."
	| its group held digest |
	digest := aBackup digest.
	held := self backupOf: digest.
	held notNil ifTrue: [
		held last ifTrue: [ ^ self refuse: 'that backup was destroyed' ].
		^ nil ].
	its := self at: aBackup lineage.
	its number = reserved ifTrue: [ ^ self refuse: 'lineage ' , its number printString , ' has not begun' ].
	its hasBody ifFalse: [ ^ self refuse: 'the body of lineage ' , its number printString , ' is given up' ].
	group := its groupNumbered: aBackup group.
	group isNil ifTrue: [ ^ self refuse: 'no group ' , aBackup group printString , ' in lineage ' , its number printString ].
	((group at: 2) includes: aMachineId) ifFalse: [ ^ self refuse: 'that machine is no voter of the group' ].
	^ { 120. aReading. aMachineId. its number. group first. digest. aBackup position. (aBackup homes collect: [ :each | { each first. each at: 2 } ]) asArray }
]

{ #category : #backups }
TesseraLineages >> destructionOf: aDigest caller: aCallerIdentity key: aKey at: aReading [
	"The record that says that the backup was destroyed, or nil for a repeat. Refused while a group of the reserved lineage starts from it. One that a group of the current lineage starts from may be gone before all its machines have begun: none begins with it any more then (confirmationFor:on:at:), and another lineage can be reserved from a backup that is left, even one that holds fewer homes."
	| held |
	(self isDone: { 121. aDigest } caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	held := self backupOf: aDigest.
	held isNil ifTrue: [ ^ self refuse: 'no backup of that digest is registered' ].
	held last ifTrue: [ ^ self refuse: 'that backup is destroyed already' ].
	(self isNeeded: aDigest) ifTrue: [ ^ self refuse: 'the reserved lineage starts from that backup: reserve another in its place first' ].
	^ { 121. aReading. aCallerIdentity. aKey. held at: 2. held at: 3. aDigest }
]

{ #category : #backups }
TesseraLineages >> backupsReplacedBy: aDigest [
	"{ the digests of the usable backups that the one of aDigest can stand in for, the newest first. how many others there are that it cannot stand in for }. It can for one that is an earlier state of its own history, for each home that this one has (doesState:hold:since:by:). That one is of an earlier lineage is not enough: the group may have begun from an older backup still, and then the other holds requests that this one never saw. Nor is it that both have the home: one that a lineage had lost begins empty in it. One of the very same state counts as neither. Refused where that backup cannot be restored itself, and while a restoration is under way, which may begin from one of them."
	| its state origins replaced var others |
	its := self backupOf: aDigest.
	its isNil ifTrue: [ ^ self refuse: 'no backup of that digest is registered' ].
	its last ifTrue: [ ^ self refuse: 'that backup is destroyed itself' ].
	(reserved isNil and: [ self current isDeclared ]) ifFalse: [ ^ self refuse: 'a restoration is under way, and may need one of them' ].
	state := { its at: 2. its at: 3. (its at: 4) first. aDigest }.
	origins := self origins.
	replaced := OrderedCollection new.
	others := 0.
	self usableBackups do: [ :each | | held |
		held := self backupOf: each first.
		({ held at: 2. held at: 3. (held at: 4) first } = (state copyFrom: 1 to: 3)) ifFalse: [
			(each last allSatisfy: [ :home | self doesState: state hold: home since: { held at: 2. held at: 3. (held at: 4) first. each first } by: origins ])
				ifTrue: [ replaced add: each first ]
				ifFalse: [ others := others + 1 ] ] ].
	^ { replaced asArray. others }
]

{ #category : #backups }
TesseraLineages >> destroyedUnder: aBlock by: aCallerIdentity [
	"How many backups that caller said to be destroyed under the key that aBlock makes of their digest."
	^ (backups keys select: [ :digest | acts includesKey: { aCallerIdentity. aBlock value: digest } ]) size
]

{ #category : #backups }
TesseraLineages >> isNeeded: aDigest [
	^ reserved notNil and: [ (lineages at: reserved) groups anySatisfy: [ :each | (each at: 3) notNil and: [ ((each at: 3) at: 3) = aDigest ] ] ]
]

{ #category : #restoring }
TesseraLineages >> reservationFor: aNumber groups: someGroups caller: aCallerIdentity key: aKey at: aReading [
	"The record that reserves a new lineage to take the place of lineage aNumber, or nil for a repeat (§6.4.3, step 1). someGroups are its groups, { number. machines. digest of the registered backup } each. A reservation gives out nothing, and the next one takes its place; its number is used once all the same.

	Refused: for another lineage than the current one; where fencing the current one would pass the bound on fenced lineages; for a group's number, or a machine, of a lineage that is or was current, so that nothing an old voter says can be taken for the new group's; for a backup that is not registered or is destroyed; where two groups would receive one home in one timeline; and where a home that some backup holds is in none of those named."
	| act |
	act := { 122. aNumber. someGroups }.
	(self isDone: act caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	aNumber = current ifFalse: [ ^ self refuse: 'lineage ' , aNumber printString , ' is not the current one' ].
	self checkBound.
	self checkGroups: someGroups.
	self checkHomesOf: someGroups.
	^ { 122. aReading. aCallerIdentity. aKey. nextNumber. aNumber. self current mechanisms. self current epoch + 1.
		(someGroups collect: [ :each | | held |
			held := self backupOf: (each at: 3).
			{ each first. (each at: 2) asArray. { held at: 2. held at: 3. each at: 3 } } ]) asArray.
		self current lease // 1000 }
]

{ #category : #restoring }
TesseraLineages >> checkBound [
	"At most TesseraProfile fencedLineagesBound lineages are fenced, the current one among them once a restoration fences it: checked at the reservation and again at the fence, since otherwise the old lineage would be stopped and no statement of type 4 could carry the new one (the approved formats, 4)."
	self fenced size < TesseraProfile fencedLineagesBound ifFalse: [
		^ self refuse: TesseraProfile fencedLineagesBound printString , ' lineages are fenced, and no further one may be' ]
]

{ #category : #restoring }
TesseraLineages >> checkGroups: someGroups [
	| numbers |
	(someGroups isArray and: [ someGroups notEmpty ]) ifFalse: [ ^ self refuse: 'a lineage without a group' ].
	numbers := Set new.
	someGroups do: [ :each | | machines held |
		(each isArray and: [ each size = 3 and: [ (TesseraTrustRecords isUnsigned: each first) and: [ each first > 0 ] ] ]) ifFalse: [ ^ self refuse: 'a group is its number, its machines and a backup''s digest' ].
		(numbers includes: each first) ifTrue: [ ^ self refuse: 'group ' , each first printString , ' twice' ].
		numbers add: each first.
		machines := each at: 2.
		(machines isArray and: [ machines notEmpty and: [ (machines allSatisfy: [ :one | one class == ByteArray and: [ one notEmpty ] ]) and: [ machines asSet size = machines size ] ] ])
			ifFalse: [ ^ self refuse: 'group ' , each first printString , ' without its machines, or with one twice' ].
		self begun do: [ :lineage |
			(lineage groupNumbered: each first) notNil ifTrue: [ ^ self refuse: 'group ' , each first printString , ' is of lineage ' , lineage number printString ].
			lineage groups do: [ :old | (old at: 2) do: [ :one | (machines includes: one) ifTrue: [ ^ self refuse: 'machine ' , one printString , ' is a voter of lineage ' , lineage number printString ] ] ] ].
		held := self backupOf: (each at: 3).
		(held isNil or: [ held last ]) ifTrue: [ ^ self refuse: 'group ' , each first printString , ' names no registered backup' ] ]
]

{ #category : #restoring }
TesseraLineages >> checkHomesOf: someGroups [
	"Each home, in each of its timelines, comes into one new group alone: two could serve it otherwise. And no home that a backup holds is left behind unsaid."
	| taken |
	taken := Set new.
	someGroups do: [ :group | ((self backupOf: (group at: 3)) at: 5) do: [ :home |
		(taken includes: home) ifTrue: [ ^ self refuse: 'home ' , home first printString , ' would come into two groups' ].
		taken add: home ] ].
	backups keysAndValuesDo: [ :digest :held |
		held last ifFalse: [ (held at: 5) do: [ :home |
			(taken includes: home) ifFalse: [ ^ self refuse: 'home ' , home first printString , ' stands in a registered backup, and in none of those named. Where that backup''s file is gone, say so (destroyed:)' ] ] ] ]
]

{ #category : #accessing }
TesseraLineages >> begun [
	"Every lineage that is or was current."
	^ (lineages keys reject: [ :each | each = reserved ]) asArray collect: [ :each | lineages at: each ]
]

{ #category : #restoring }
TesseraLineages >> fenceOf: aNumber at: aSession caller: aCallerIdentity key: aKey at: aReading [
	"The record that fences lineage aNumber with the session fence aSession, for the lineage reserved, or nil for a repeat (§6.4.3, step 2). It cannot be taken back. The homes are looked at once more, since backups may have been registered after the reservation (checkHomesOf:)."
	(self isDone: { 123. aNumber } caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	aNumber = current ifFalse: [ ^ self refuse: 'lineage ' , aNumber printString , ' is not the current one' ].
	reserved isNil ifTrue: [ ^ self refuse: 'no lineage is reserved to take the place of lineage ' , aNumber printString ].
	self checkBound.
	self checkHomesOf: ((lineages at: reserved) groups collect: [ :each | { each first. each at: 2. (each at: 3) at: 3 } ]).
	^ { 123. aReading. aCallerIdentity. aKey. aNumber. self current epoch. aSession. reserved }
]

{ #category : #restoring }
TesseraLineages >> recoveryOf: aGroup in: aNumber from: aBackup reading: aLineage as: aDigest caller: aCallerIdentity key: aKey at: aReading [
	"The record by which group aGroup of lineage aNumber begins from aBackup (TesseraBackupRecord), the state that a reconciliation recovered of the same old group, or of one that itself began from that backup, and no longer from the backup named at the reservation; or nil where that stands (§6.4.3, step 5; TM9's slice 9e2). aLineage is the one whose voters were read for it, of which one at least is kept: that they were is what the record says where they showed nothing more. aDigest stands for what the deployment had said of them when they were read (digestOfRows:): where it has said something else since, they are to be read again. Refused too while nobody has said what became of a voter of another lineage that the group could go on from as well, since taking this one shuts out that one. It has to go at least as far and to hold every home of that one. Refused before the last lease of the old lineage has surely run out, since its voters may still commit until then, and once a machine of the group was given the backup: all of them begin with the same bytes."
	| its origin held source unsaid |
	self isDone: { 127. aNumber. aGroup. aBackup digest. aLineage } caller: aCallerIdentity key: aKey.
	aNumber = current ifFalse: [ ^ self refuse: 'lineage ' , aNumber printString , ' is not the current one' ].
	its := self current groupNumbered: aGroup.
	(its notNil and: [ (its at: 3) notNil ]) ifFalse: [ ^ self refuse: 'no group ' , aGroup printString , ' of lineage ' , aNumber printString , ' starts from a backup' ].
	origin := its at: 3.
	source := (self keptSourcesOf: aGroup) detect: [ :each | each first = aLineage ] ifNone: [ nil ].
	held := self backupOf: (origin at: 3).
	((origin at: 3) = aBackup digest and: [ held last not and: [ (self current isDeclared or: [ self hasBegun: its ]) or: [ source notNil and: [ source last ] ] ] ]) ifTrue: [ ^ nil ].
	self current isDeclared ifTrue: [ ^ self refuse: 'lineage ' , aNumber printString , ' is in service: no backup is installed any more' ].
	aReading < self activationAt ifTrue: [ ^ self refuse: 'a lease of the old lineage may still be in force' ].
	(self hasBegun: its) ifTrue: [ ^ self refuse: 'a machine of group ' , aGroup printString , ' has its backup already' ].
	((origin at: 3) = aBackup digest or: [ aBackup lineage = aLineage and: [ self doesGroup: aBackup group of: aBackup lineage goOnFrom: origin by: self origins ] ])
		ifFalse: [ ^ self refuse: 'that is no state of the group that this one starts from' ].
	(aBackup position first >= (held at: 4) first and: [ (held at: 5) allSatisfy: [ :home | aBackup homes anySatisfy: [ :each | each first = home first and: [ (each at: 2) = (home at: 2) ] ] ] ])
		ifFalse: [ ^ self refuse: 'it lacks something that the backup of the group holds' ].
	(self current groups anySatisfy: [ :each | each first ~= aGroup and: [ (each at: 3) notNil and: [ ((self backupOf: ((each at: 3) at: 3)) at: 5) anySatisfy: [ :home | aBackup homes anySatisfy: [ :other | other first = home first and: [ (other at: 2) = (home at: 2) ] ] ] ] ] ])
		ifTrue: [ ^ self refuse: 'a home of it would come into two groups' ].
	source isNil ifTrue: [ ^ self refuse: 'no voter of lineage ' , aLineage printString , ' that group ' , aGroup printString , ' could go on from is kept' ].
	unsaid := self unsaidOf: aGroup.
	unsaid isEmpty ifFalse: [ ^ self refuse: 'nobody said yet what became of ' , (self wordsOf: unsaid) , ': what is taken now may shut it out' ].
	(self digestOfVotersOf: aLineage for: aGroup) = aDigest ifFalse: [ ^ self refuse: 'what is said of the voters of lineage ' , aLineage printString , ' has changed since they were read: read them again' ].
	^ { 127. aReading. aCallerIdentity. aKey. aNumber. aGroup. aBackup digest. aBackup position. (aBackup homes collect: [ :each | { each first. each at: 2 } ]) asArray. aBackup lineage. aBackup group. aLineage }
]

{ #category : #private }
TesseraLineages >> hasBegun: aGroup [
	"Whether a machine of aGroup, one of the current lineage, was given its backup."
	^ (aGroup at: 2) anySatisfy: [ :machine | (self storageOf: { aGroup first. machine }) notNil ]
]

{ #category : #private }
TesseraLineages >> origins [
	"How the logs of every group of every lineage come out of each other."
	^ TesseraOrigins of: (self all inject: #() asArray into: [ :rows :lineage |
		rows , ((lineage groups collect: [ :each | { lineage number. each first. (each at: 3) ifNotNil: [ :origin | self stateOf: origin ] } ]) asArray) ])
]

{ #category : #private }
TesseraLineages >> doesGroup: aGroupNumber of: aLineage goOnFrom: anOrigin by: someOrigins [
	"Whether the log of that group goes on from anOrigin, { lineage. group. digest }, with every home of it: where a lineage was parted into several groups, each has its own homes alone."
	| its homes |
	(someOrigins doesLogOf: { aLineage. aGroupNumber } goOnFrom: (self stateOf: anOrigin)) ifFalse: [ ^ false ].
	its := ((self at: aLineage) groupNumbered: aGroupNumber) at: 3.
	(its isNil or: [ aLineage = anOrigin first and: [ aGroupNumber = (anOrigin at: 2) ] ]) ifTrue: [ ^ true ].
	homes := (self backupOf: (its at: 3)) at: 5.
	^ ((self backupOf: (anOrigin at: 3)) at: 5) allSatisfy: [ :home | homes anySatisfy: [ :each | each first = home first and: [ (each at: 2) = (home at: 2) ] ] ]
]

{ #category : #private }
TesseraLineages >> stateOf: anOrigin [
	"What a group begins from, { lineage. group. digest } of a registered backup or a recovered state, with the index at which it ends (TesseraOrigins)."
	^ { anOrigin first. anOrigin at: 2. ((self backupOf: (anOrigin at: 3)) at: 4) first. anOrigin at: 3 }
]

{ #category : #journal }
TesseraLineages >> applyRecovery: aRecord [
	| its |
	its := lineages at: (aRecord at: 5).
	"One that was said to be destroyed is there again."
	((self backupOf: (aRecord at: 7)) ifNil: [ true ] ifNotNil: [ :held | held last ]) ifTrue: [
		backups at: (aRecord at: 7) put: { nil. aRecord at: 10. aRecord at: 11. aRecord at: 8. (aRecord at: 9) collect: [ :each | each asReadOnlyCopy ]. false } asReadOnlyCopy ].
	lineages at: (aRecord at: 5) put: (its withGroup: (aRecord at: 6) from: { aRecord at: 10. aRecord at: 11. aRecord at: 7 } asReadOnlyCopy).
	examined add: { aRecord at: 5. aRecord at: 6. aRecord at: 12 } asReadOnlyCopy.
	self noteRestorer: (aRecord at: 3).
	self noteAct: { 127. aRecord at: 5. aRecord at: 6. aRecord at: 7. aRecord at: 12 } of: aRecord
]

{ #category : #restoring }
TesseraLineages >> confirmationFor: aPlace on: aStorage at: aReading [
	"The record that confirms the backup of aPlace's group to its machine on aStorage, or nil where that storage has it already (the approved formats, 3): the lineage's group and machine, before the lineage is in service, and to one storage once. A machine that lost its disk after that does not install the backup again: what it confirmed meanwhile would be forgotten. Refused also for a storage that holds a voter of another place or of an old lineage, which must not be written over, and before the old voters were looked at (obstacleFor:)."
	| lineage group its |
	lineage := self current.
	(aStorage class == ByteArray and: [ aStorage size = 16 ]) ifFalse: [ ^ self refuse: 'a storage is named by 16 bytes' ].
	group := lineage groupNumbered: aPlace first.
	(group notNil and: [ (group at: 2) includes: (aPlace at: 2) ]) ifFalse: [ ^ self refuse: 'no such place in lineage ' , lineage number printString ].
	(group at: 3) isNil ifTrue: [ ^ self refuse: 'lineage ' , lineage number printString , ' starts from no backup' ].
	lineage isDeclared ifTrue: [ ^ self refuse: 'lineage ' , lineage number printString , ' is in service: no backup is installed any more' ].
	its := self storageOf: aPlace.
	its = aStorage ifTrue: [ ^ nil ].
	its notNil ifTrue: [ ^ self refuse: 'that place has its backup on another storage' ].
	(self backupOf: ((group at: 3) at: 3)) last ifTrue: [ ^ self refuse: 'the backup that group ' , aPlace first printString , ' starts from was destroyed: another lineage has to be reserved' ].
	(self obstacleFor: aPlace first) ifNotNil: [ :why | ^ self refuse: why ].
	(storages includes: aStorage) ifTrue: [ ^ self refuse: 'that storage holds another voter' ].
	^ { 126. aReading. aPlace at: 2. aStorage. lineage number. aPlace first. (group at: 3) at: 3 }
]

{ #category : #restoring }
TesseraLineages >> storageOf: aPlace [
	"The storage confirmed for aPlace of the current lineage, or nil."
	^ storages at: { current. aPlace first. aPlace at: 2 } ifAbsent: [ nil ]
]

{ #category : #restoring }
TesseraLineages >> noteStorage: aStorage of: aMachineId in: aGroup [
	"A voter of the current lineage has its log on aStorage, as its first lease says."
	storages at: { current. aGroup. aMachineId } asReadOnlyCopy put: aStorage
]

{ #category : #restoring }
TesseraLineages >> show: aPlace at: aReading [
	"The machine of aPlace said, at aReading, that it runs on the storage confirmed for it, which the authority has compared."
	shown at: { aPlace first. aPlace at: 2 } asReadOnlyCopy put: aReading
]

{ #category : #restoring }
TesseraLineages >> isShown: aPlace at: aReading [
	| last |
	last := shown at: { aPlace first. aPlace at: 2 } ifAbsent: [ ^ false ].
	^ aReading - last <= TesseraProfile storageShownForMicros
]

{ #category : #restoring }
TesseraLineages >> emptyPlacesAt: aReading [
	"The places of the current lineage whose machines have not shown lately that they run on the storage confirmed for them, { group. machine } each: what the deployment is told of before it returns to service (the approved formats, 7)."
	^ (self current places reject: [ :each | self isShown: each at: aReading ]) asArray
]

{ #category : #restoring }
TesseraLineages >> baselineOf: aNumber accepting: somePlaces caller: aCallerIdentity key: aKey at: aReading [
	"The record that declares the recovered baseline of lineage aNumber, after which it is in service, or nil for a repeat (§6.4.3, step 6). somePlaces are the empty places that the deployment accepts, and they are exactly the empty ones: refused where one is empty that they do not name, or not empty and named; and where a group would be left without a majority, which could never commit anything. Refused before the wait after the last lease of the old lineage has ended."
	| empty accepted |
	(self isDone: { 124. aNumber. somePlaces } caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	aNumber = current ifFalse: [ ^ self refuse: 'lineage ' , aNumber printString , ' is not the current one' ].
	self current isDeclared ifTrue: [ ^ self refuse: 'lineage ' , aNumber printString , ' is in service' ].
	aReading < self activationAt ifTrue: [ ^ self refuse: 'a lease of the old lineage may still be in force' ].
	empty := self emptyPlacesAt: aReading.
	accepted := (somePlaces collect: [ :each | { each first. each at: 2 } ]) asArray.
	empty do: [ :each | (accepted includes: each) ifFalse: [ ^ self refuse: 'the place of ' , each last printString , ' in group ' , each first printString , ' is empty, and was not accepted so' ] ].
	accepted do: [ :each | (empty includes: each) ifFalse: [ ^ self refuse: 'the place of ' , each last printString , ' in group ' , each first printString , ' is not empty' ] ].
	self current groups do: [ :group |
		(empty count: [ :each | each first = group first ]) * 2 >= (group at: 2) size ifTrue: [ ^ self refuse: 'group ' , group first printString , ' has no majority' ] ].
	^ { 124. aReading. aCallerIdentity. aKey. aNumber. accepted }
]

{ #category : #restoring }
TesseraLineages >> keepingOf: aPlace in: aNumber as: aKind digest: aDigestOrNil caller: aCallerIdentity key: aKey at: aReading [
	"The record that says whether the state of the voter aPlace, { group. machine }, of the fenced lineage aNumber is retained (§6.4.3, 'A record of what was kept'): aKind 1 in place, 2 as a copy made after its lease had run out, 3 as a copy made earlier, which shows what ran and never what did not, 0 not; aDigestOrNil is its directory's (TesseraKeptDirectory digest), by which it is known again. nil for a repeat, and where the same is recorded. A later record takes the place of an earlier one: a copy that was made first stands in for a voter that somebody started again.

	That one is kept is refused before the last lease of that lineage has surely run out, since what the voter still wrote would be missing from it; that a voter is lost may be said at once. Refused also for a voter that never had a lease, which acknowledged nothing; and once the body is given up."
	| its group row storage |
	row := { aKind. aDigestOrNil }.
	(self isDone: { 128. aNumber. aPlace first. aPlace last. row } caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	its := self at: aNumber.
	its isFenced ifFalse: [ ^ self refuse: 'lineage ' , aNumber printString , ' is not fenced' ].
	its hasBody ifFalse: [ ^ self refuse: 'the body of lineage ' , aNumber printString , ' is given up' ].
	(aKind ~= 0 and: [ its guardEndsAt notNil and: [ aReading < its guardEndsAt ] ]) ifTrue: [ ^ self refuse: 'a lease of lineage ' , aNumber printString , ' may still be in force, and its voter still write' ].
	group := its groupNumbered: aPlace first.
	(group notNil and: [ (group at: 2) includes: aPlace last ]) ifFalse: [ ^ self refuse: 'no such place in lineage ' , aNumber printString ].
	(aKind = 0 ifTrue: [ aDigestOrNil isNil ] ifFalse: [ (aKind class == SmallInteger and: [ aKind between: 1 and: 3 ]) and: [ aDigestOrNil class == ByteArray and: [ aDigestOrNil size = 48 ] ] ])
		ifFalse: [ ^ self refuse: 'a voter is kept in place or as a copy, with the digest of its directory, or not' ].
	storage := storages at: { aNumber. aPlace first. aPlace last } ifAbsent: [ nil ].
	(aKind > 0 and: [ storage isNil ]) ifTrue: [ ^ self refuse: 'that voter never had a lease, and nothing that it holds shows anything' ].
	(kept at: { aNumber. aPlace first. aPlace last } ifAbsent: [ nil ]) = row ifTrue: [ ^ nil ].
	^ { 128. aReading. aCallerIdentity. aKey. aNumber. aPlace first. aPlace last. aKind. storage. aDigestOrNil }
]

{ #category : #restoring }
TesseraLineages >> keptOf: aNumber [
	"What a reconciliation may read of lineage aNumber: { group. machine. the storage on which it had its leases, or nil. kind. digest or nil } of each voter, the kind nil where the deployment has not said yet what became of it, and 0 for every voter once the body is given up (§6.4.3)."
	| its |
	its := self at: aNumber.
	^ (its places collect: [ :place | | row |
		row := its hasBody
			ifTrue: [ kept at: { aNumber. place first. place last } ifAbsent: [ { nil. nil } ] ]
			ifFalse: [ { 0. nil } ].
		{ place first. place last. storages at: { aNumber. place first. place last } ifAbsent: [ nil ]. row first. row last } asReadOnlyCopy ]) asArray
]

{ #category : #restoring }
TesseraLineages >> obstacleFor: aGroupNumber [
	"Why no machine of that group of the current lineage may begin yet, in words, or nil. The first that begins settles what the group begins from (recoveryOf:in:from:reading:as:caller:key:at:), and what the old voters show beyond the backup could then only be told of its requests, and not be brought back. So the deployment says first of every voter that the group could go on from (sourcesOf:) and that ever had a storage what became of it (keepingOf:in:as:digest:caller:key:at:), and where one of them is kept, somebody has had the state recovered from those of its lineage, even where that is the backup's, and again where another was found since. Once a machine has begun there is nothing left to protect, and the others follow it."
	| unsaid unread |
	(self hasBegun: (self current groupNumbered: aGroupNumber)) ifTrue: [ ^ nil ].
	unsaid := self unsaidOf: aGroupNumber.
	unsaid isEmpty ifFalse: [ ^ 'nobody said yet what became of ' , (self wordsOf: unsaid) , ': what it holds may go beyond the backup' ].
	unread := (self keptSourcesOf: aGroupNumber) reject: [ :each | each last ].
	unread isEmpty ifFalse: [ ^ 'what the old voters of lineage ' , (self wordsOf: (unread collect: [ :each | each first printString ])) , ' hold beyond the backup was not brought back yet, and a machine that begins now would shut it out' ].
	^ nil
]

{ #category : #restoring }
TesseraLineages >> unsaidOf: aGroupNumber [
	"The voters that the group could go on from and that ever had a storage, of which the deployment has not said what became of them, in words."
	| unsaid |
	unsaid := OrderedCollection new.
	(self sourcesOf: aGroupNumber) do: [ :each | each last do: [ :row | ((row at: 3) notNil and: [ (row at: 4) isNil ]) ifTrue: [ unsaid add: (row at: 2) utf8Decoded , ' of lineage ' , each first printString ] ] ].
	^ unsaid asArray
]

{ #category : #restoring }
TesseraLineages >> digestOfVotersOf: aLineage for: aGroupNumber [
	"What stands for what the deployment says now of the voters of aLineage that the group could go on from (digestOfRows:)."
	^ self class digestOfRows: ((self sourcesOf: aGroupNumber) detect: [ :each | each first = aLineage ]) last
]

{ #category : #restoring }
TesseraLineages class >> digestOfRows: someRows [
	"What stands for someRows of keptOf:, by which a reader of the voters says later which ones it read."
	^ TesseraSha384 digestOf: (TesseraTce encode: (someRows collect: [ :each | { each first. each at: 2. each at: 4. each at: 5 } ]) asArray)
]

{ #category : #private }
TesseraLineages >> wordsOf: someStrings [
	^ someStrings inject: '' into: [ :words :each | words isEmpty ifTrue: [ each ] ifFalse: [ words , ', ' , each ] ]
]

{ #category : #restoring }
TesseraLineages >> sourcesOf: aGroupNumber [
	"The old voters whose logs go on from what that group of the current lineage begins from: { the lineage. their rows of keptOf: } for each fenced lineage that has such a group. A lineage may be given up before a backup of its own was made, and then the voters of the one before it are such ones still. One that was never in service counts too, since it may have begun with what was recovered of the one before it. One whose body was given up does not."
	| origin origins |
	origin := (self current groupNumbered: aGroupNumber) at: 3.
	origin isNil ifTrue: [ ^ #() ].
	origins := self origins.
	^ ((self fenced select: [ :each | each hasBody ]) collect: [ :each |
		{ each number. ((self keptOf: each number) select: [ :row | self doesGroup: row first of: each number goOnFrom: origin by: origins ]) asArray } ]) reject: [ :each | each last isEmpty ]
]

{ #category : #restoring }
TesseraLineages >> keptSourcesOf: aGroupNumber [
	"{ the lineage. whether somebody has had the group's state recovered from its voters since the last of them was said to be kept } of each of sourcesOf: that has a voter which is kept."
	^ ((self sourcesOf: aGroupNumber) select: [ :each | each last anySatisfy: [ :row | (row at: 4) notNil and: [ (row at: 4) > 0 ] ] ])
		collect: [ :each | { each first. examined includes: { current. aGroupNumber. each first } } asReadOnlyCopy ]
]

{ #category : #restoring }
TesseraLineages >> beginningOf: aGroup [
	"The index after which the log of aGroup, { number. machines. origin } of a lineage, begins: 0, or where the backup ends that it began from."
	^ (aGroup at: 3) isNil ifTrue: [ 0 ] ifFalse: [ ((self backupOf: ((aGroup at: 3) at: 3)) at: 4) first ]
]

{ #category : #restoring }
TesseraLineages >> restorationThatMayNeed: aNumber [
	"Why nothing of the body of lineage aNumber is given up now, in words, or nil: a restoration is under way, from the reservation of its lineage until the current one has declared its baseline (finding 51)."
	reserved isNil ifFalse: [
		^ 'lineage ' , reserved printString , ' is reserved, and may still need what the machines of lineage ' , aNumber printString , ' kept: withdraw the reservation, or wait until that lineage is in service' ].
	self current isDeclared ifFalse: [
		^ 'lineage ' , current printString , ' has not declared its baseline yet, and may still need what the machines of lineage ' , aNumber printString , ' kept' ].
	^ nil
]

{ #category : #restoring }
TesseraLineages >> surrenderOf: aNumber unasked: aBoolean caller: aCallerIdentity key: aKey at: aReading [
	"The record that gives up the body of the fenced lineage aNumber, with what that leaves (leftBy:), or nil for a repeat (§6.4.3, 'Giving the body up'). It cannot be taken back; refused while a restoration is under way (finding 51, T105), from the reservation of its lineage until the current one has declared its baseline, or until the reservation is withdrawn: it may have nothing else left that shows what was acknowledged. That holds under every policy. Where aBoolean is false it is refused too while the body may still be needed (needOf:); where it is true the body is given up whatever is open. Its fence stays."
	| its |
	(self isDone: { 125. aNumber } caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	its := self at: aNumber.
	its isFenced ifFalse: [ ^ self refuse: 'lineage ' , aNumber printString , ' is not fenced' ].
	its hasBody ifFalse: [ ^ self refuse: 'the body of lineage ' , aNumber printString , ' is given up already' ].
	(self restorationThatMayNeed: aNumber) ifNotNil: [ :why | ^ self refuse: why ].
	aBoolean ifFalse: [ (self needOf: aNumber) ifNotNil: [ :why | ^ self refuse: why ] ].
	^ { 125. aReading. aCallerIdentity. aKey. aNumber. aBoolean } , ((self leftBy: aNumber) copyFrom: 2 to: 5)
]

{ #category : #retention }
TesseraLineages class >> retentions [
	"How long a deployment may keep what the machines of an ended lineage retained, by their numbers in record 132 (finding 53, T109): #whileABackupNeedsThem, which stands until another is stated, while one of them may be needed to settle a request again, after a group began from a backup that lacks it; #untilSettled, until the homes know what became of every request of that lineage, whatever a backup lacks."
	^ #(#whileABackupNeedsThem #untilSettled)
]

{ #category : #retention }
TesseraLineages class >> wordsForRetention: aSymbol [
	"What goes on with 'old data are kept'."
	^ aSymbol == #untilSettled
		ifTrue: [ 'until what they show is settled, and no backup is waited for' ]
		ifFalse: [ 'while a backup needs them' ]
]

{ #category : #retention }
TesseraLineages >> retention [
	"The deployment's policy, one of TesseraLineages class retentions."
	^ retention
]

{ #category : #retention }
TesseraLineages >> retentionRecord: aSymbol at: aReading [
	"The record that states the policy anew, or nil where it stands already; TesseraAuthorityRefused for what is none."
	| number |
	number := (1 to: self class retentions size) detect: [ :i | (self class retentions at: i) == aSymbol ] ifNone: [ nil ].
	number isNil ifTrue: [ ^ self refuse: 'old data are kept #whileABackupNeedsThem or #untilSettled, and in no other way' ].
	aSymbol == retention ifTrue: [ ^ nil ].
	^ { 132. aReading. number }
]

{ #category : #retention }
TesseraLineages >> settlementsAt: aHome in: aGroup open: someRuns through: anIndex at: aReading [
	"The records of what aHome, of group aGroup of the current lineage, says that it knows: what became of every request of each fenced lineage that issued no session of someRuns, those under which something is open there; it says so having applied its group's log through anIndex. Once for each lineage, since a home never forgets what it settled, and none where that is known without its word (knownAt:in:group:of:); none before the current lineage serves, and none about which no body is left that may be needed (needOf:)."
	| open fenced |
	((self current groupNumbered: aGroup) notNil and: [ self current isDeclared ]) ifFalse: [ ^ #() ].
	open := TesseraIdRuns fromRuns: someRuns.
	fenced := self fenced.
	^ ((fenced select: [ :each | (fenced anySatisfy: [ :later | later number >= each number and: [ later hasBody ] ])
		and: [ (self knownAt: aHome in: current group: aGroup of: each number) isNil
		and: [ ((self sessionsOf: each number) intersection: open) isEmpty ] ] ])
		collect: [ :each | { 133. aReading. current. aGroup. aHome. each number. anIndex } ]) asArray
]

{ #category : #retention }
TesseraLineages >> sessionsOf: aNumber [
	"Every session that the fenced lineage aNumber issued: those after the fence of the one before it, through its own (lineageOfSession:)."
	| before |
	before := self fenced inject: 0 into: [ :high :each | each number < aNumber ifTrue: [ high max: each fence ] ifFalse: [ high ] ].
	^ TesseraIdRuns from: before + 1 to: (self at: aNumber) fence
]

{ #category : #retention }
TesseraLineages >> mayBeKeptOf: aNumber [
	"Whether a voter of lineage aNumber may show something still: the deployment said that its state is kept, or said nothing of one that had a storage (unspokenOf:). Also once the body is given up."
	^ (self unspokenOf: aNumber) notEmpty or: [
		(self at: aNumber) places anySatisfy: [ :place | (kept at: { aNumber. place first. place last } ifAbsent: [ #(0) ]) first > 0 ] ]
]

{ #category : #retention }
TesseraLineages >> unspokenOf: aNumber [
	"The names of the voters of lineage aNumber that had a storage, and of which the deployment has not said what became of them. None that a group could go on from is left so (obstacleFor:), but one of a lineage from which the present one did not go on may be: its disk may be there, and show what nothing else does."
	^ ((self at: aNumber) places select: [ :place | | key |
		key := { aNumber. place first. place last }.
		(storages includesKey: key) and: [ (kept includesKey: key) not ] ]) asArray collect: [ :place | place last utf8Decoded ]
]

{ #category : #retention }
TesseraLineages >> noteHome: aHome [
	"aHome is created, in the current lineage."
	born at: aHome put: current
]

{ #category : #retention }
TesseraLineages >> homesOf: aGroup [
	"The homes with which aGroup, { number. machines. origin } of a lineage, began; none of a group of the first lineage."
	^ (aGroup at: 3) isNil ifTrue: [ #() ] ifFalse: [ ((self backupOf: ((aGroup at: 3) at: 3)) at: 5) collect: [ :each | each first ] ]
]

{ #category : #retention }
TesseraLineages >> doesState: aState hold: aHome since: anotherState by: someOrigins [
	"Whether aState, { lineage. group. index. digest }, has for aHome all that anotherState had: this is an earlier state of its history, or the same, and every state on the way from which a group began has the home. One that lacks it has it begin empty, and what it had had before is not in any later one, though they name it. Each digest is one of a backup or of a recovered state that I know."
	^ (someOrigins wayFrom: aState to: anotherState)
		ifNil: [ false ]
		ifNotNil: [ :way | way allSatisfy: [ :each | ((self backupOf: (each at: 4)) at: 5) anySatisfy: [ :home | home first = aHome ] ] ]
]

{ #category : #retention }
TesseraLineages >> bornThrough: aNumber [
	"The homes that were created before the fenced lineage aNumber ended, ascending. Its machines may have served each: a home is served where the nodes are told of it, also where the state that the group began from lacks it, and then it began empty."
	^ (born keys select: [ :home | (born at: home) <= aNumber ]) asArray sorted: [ :a :b | a <= b ]
]

{ #category : #retention }
TesseraLineages >> lineagesShownBy: aNumber about: aHome beyond: aState by: someOrigins [
	"The numbers of the lineages of whose requests at aHome the machines of the fenced lineage aNumber may show something that aState, { lineage. group. index. digest }, lacks. That lineage itself always. Those before it only in two cases: where its group began with something for that home that is not in the history of aState (doesState:hold:since:by:), as with what was recovered of machines that are lost by now; and where the home was told in that lineage what machines of an earlier one show (an order of kind 1), which then stands in its log. Otherwise aState has whatever of those lineages it began with."
	| its beganWithMore |
	its := (self at: aNumber) groups select: [ :group | (self homesOf: group) includes: aHome ].
	beganWithMore := its anySatisfy: [ :group | (self doesState: aState hold: aHome since: (self stateOf: (group at: 3)) by: someOrigins) not ].
	(beganWithMore or: [ orders anySatisfy: [ :each | (each at: 2) = aNumber and: [ (each at: 4) = aHome and: [ (each at: 5) = 1 ] ] ] ]) ifFalse: [ ^ { aNumber } ].
	^ ((self fenced collect: [ :each | each number ]) select: [ :each | each <= aNumber ]) asArray
]

{ #category : #retention }
TesseraLineages >> knownAt: aHome in: aLineage group: aGroup of: aNumber [
	"From which index of the log of that group on every state of it is known to hold, for aHome, what became of every request made under a session of the fenced lineage aNumber; or nil. 0 where there is nothing to know: that lineage issued no session, or the home was created after it. That a lineage began without the home is no such case: its nodes may have served it, begun empty. Where the group began, if the state that it began from held it already, for what was settled stays so in every later lineage. Otherwise where the home said so first (settlementsAt:in:open:through:at:); it may have known before."
	| group origin |
	((self sessionsOf: aNumber) isEmpty or: [ (born at: aHome ifAbsent: [ 0 ]) > aNumber ]) ifTrue: [ ^ 0 ].
	group := (self at: aLineage) groupNumbered: aGroup.
	origin := group isNil ifTrue: [ nil ] ifFalse: [ group at: 3 ].
	(origin notNil and: [ (self homesOf: group) includes: aHome ]) ifTrue: [ | held |
		held := self knownAt: aHome in: origin first group: (origin at: 2) of: aNumber.
		(held notNil and: [ held <= (self beginningOf: group) ]) ifTrue: [ ^ self beginningOf: group ] ].
	^ settled at: { aLineage. aGroup. aHome. aNumber } ifAbsent: [ nil ]
]

{ #category : #retention }
TesseraLineages >> homesOpenIn: aNumber [
	"{ group. home } for each home that a present group began with, and of which it is not known that it knows what became of every request which those may show (lineagesShownBy:about:beyond:by:)."
	| open origins |
	open := OrderedCollection new.
	origins := self origins.
	self current groups do: [ :group | (self homesOf: group) do: [ :home |
		((self lineagesShownBy: aNumber about: home beyond: (self stateOf: (group at: 3)) by: origins) anySatisfy: [ :old | (self knownAt: home in: current group: group first of: old) isNil ])
			ifTrue: [ open add: { group first. home } asReadOnlyCopy ] ] ].
	^ open asArray
]

{ #category : #retention }
TesseraLineages >> homesLostSince: aNumber [
	"The homes that the machines of lineage aNumber may have served, ascending, and that a later lineage on the way to the present one began without: what one of them had is in no present state, also where the nodes serve it again, begun empty, and a later state names it. What those machines kept may be all that shows it."
	| origins |
	origins := self origins.
	^ ((self bornThrough: aNumber) reject: [ :home | self current groups anySatisfy: [ :group | self hasGroup: group hold: home since: aNumber by: origins ] ]) asArray
]

{ #category : #retention }
TesseraLineages >> hasGroup: aGroup hold: aHome since: aNumber by: someOrigins [
	"Whether each state on the way to aGroup of the current lineage, from which a lineage after aNumber began, has aHome."
	| var begun |
	(aGroup at: 3) isNil ifTrue: [ ^ false ].
	begun := current.
	^ (someOrigins from: (self stateOf: (aGroup at: 3))) allSatisfy: [ :state | | isLater |
		isLater := begun > aNumber.
		begun := state first.
		isLater not or: [ ((self backupOf: (state at: 4)) at: 5) anySatisfy: [ :home | home first = aHome ] ] ]
]

{ #category : #retention }
TesseraLineages >> doesBackup: aRow showSettled: aNumber [
	"Whether the backup aRow, as usableBackups tells it, is known to hold what became of every request of the fenced lineage aNumber, for each of its homes: it ends where that holds of its group's log, or after that (knownAt:in:group:of:). Of a backup of that lineage itself, or of an earlier one, nothing of the kind is known, unless there is nothing to know. Positions and the homes' words count in the same log, and no clock does: a backup may be cut before a home settles and be registered after it."
	^ aRow last allSatisfy: [ :home | | index |
		index := self knownAt: home in: (aRow at: 3) group: (aRow at: 4) of: aNumber.
		index notNil and: [ index <= (aRow at: 5) ] ]
]

{ #category : #retention }
TesseraLineages >> mayBackup: aRow need: aNumber by: someOrigins [
	"Whether a group that began from the backup aRow, as usableBackups tells it, might have to read the machines of the fenced lineage aNumber: for one of its homes it is not known to hold what became of every request that those may show and it may lack (lineagesShownBy:about:beyond:by:)."
	^ aRow last anySatisfy: [ :home |
		(self lineagesShownBy: aNumber about: home beyond: { aRow at: 3. aRow at: 4. aRow at: 5. aRow first } by: someOrigins) anySatisfy: [ :old |
			(self doesBackup: (aRow copyFrom: 1 to: 5) , { { home } } showSettled: old) not ] ]
]

{ #category : #retention }
TesseraLineages >> backupsLacking: aNumber [
	"The usable backups, as usableBackups tells them, from which a group would begin that might have to read the machines of the fenced lineage aNumber again (finding 53)."
	| origins |
	origins := self origins.
	^ (self usableBackups select: [ :each | self mayBackup: each need: aNumber by: origins ]) asArray
]

{ #category : #retention }
TesseraLineages >> needOf: aNumber [
	"Why what the machines of the fenced lineage aNumber kept may still be needed, in words, or nil: a home may learn from it, a home that is lost may stand in it alone, or, under the policy #whileABackupNeedsThem, a backup may be restored that is not known to hold what was settled. nil where nothing is kept of its voters. It may not be the requests of that lineage alone that count (lineagesShownBy:about:beyond:by:)."
	| open lost unspoken lacking requests |
	(self mayBeKeptOf: aNumber) ifFalse: [ ^ nil ].
	requests := self class wordsForRequestsThrough: aNumber.
	unspoken := self unspokenOf: aNumber.
	open := self homesOpenIn: aNumber.
	open isEmpty ifFalse: [
		^ 'not every home has said that it knows what became of ' , requests , ' (missing: ' , (self wordsOf: (open collect: [ :each | 'home ' , each last printString ])) , '), and what may be left of ' , (self wordsOf: (self namesKeptOf: aNumber) , unspoken) , ' may show it: settle:from:reading:like: first. '
			, (unspoken isEmpty ifTrue: [ '' ] ifFalse: [ 'Nobody has said yet what became of ' , (self wordsOf: unspoken) , ' (keep:of:lineage:in:as: or lost:of:lineage:). ' ])
			, (self wordsForEarlier: aNumber of: open)
			, 'Where they were read already and show no more, giveUpUnaskedTheBodyOf: goes ahead' ].
	lost := self homesLostSince: aNumber.
	lost isEmpty ifFalse: [
		^ 'a later lineage began without ' , (self wordsOf: (lost collect: [ :each | 'home ' , each printString ])) , ', and what the machines of lineage ' , aNumber printString , ' kept may be all that shows what it had: another restoration could bring it back from there. Where it is not to come back, giveUpUnaskedTheBodyOf: goes ahead' ].
	retention == #untilSettled ifTrue: [ ^ nil ].
	lacking := self backupsLacking: aNumber.
	lacking isEmpty ifTrue: [ ^ nil ].
	^ 'what became of ' , requests , ' is not known to be in ' , lacking size printString , ' of the backups that may still be restored, and a group that began from one of them might have to read these machines again: '
		, (self class wordsForBackups: (self rowsOf: lacking) of: lacking size)
		, '. Wait for a new backup of the present group, destroy these, and say so (destroyedAllThatIsReplacedBy: names the new one''s file, destroyed: one of these). How long old data are kept is the deployment''s to say (TesseraTrustSetup keepOldData:). giveUpUnaskedTheBodyOf: goes ahead as it is'
]

{ #category : #retention }
TesseraLineages >> wordsForEarlier: aNumber of: someHomes [
	"What settle:from:reading:like: cannot do for someHomes (homesOpenIn:), where the machines of lineage aNumber may show requests of the lineages before it: a report tells of the requests of the lineage alone whose voters were read (TesseraReconciliation)."
	| origins |
	origins := self origins.
	^ (someHomes anySatisfy: [ :each | (self lineagesShownBy: aNumber about: each last beyond: (self stateOf: ((self current groupNumbered: each first) at: 3)) by: origins) size > 1 ])
		ifTrue: [ 'What they show of the requests made before lineage ' , aNumber printString , ' began, that step does not tell: only another restoration brings it back, from the backup that lineage ' , aNumber printString , ' began from or an older one, and with these machines read. ' ]
		ifFalse: [ '' ]
]

{ #category : #retention }
TesseraLineages >> namesKeptOf: aNumber [
	"The names of the voters of lineage aNumber of which the deployment said that their state is kept."
	^ ((self at: aNumber) places select: [ :place | (kept at: { aNumber. place first. place last } ifAbsent: [ #(0) ]) first > 0 ]) asArray collect: [ :place | place last utf8Decoded ]
]

{ #category : #retention }
TesseraLineages class >> wordsForRequestsThrough: aNumber [
	"The requests that the machines of lineage aNumber may show: its own, and those of the lineages before it."
	^ aNumber = 1 ifTrue: [ 'the requests of lineage 1' ] ifFalse: [ 'the requests of the lineages 1 to ' , aNumber printString ]
]

{ #category : #retention }
TesseraLineages >> rowsOf: someBackups [
	"{ digest. the machine that made it, or nil for a recovered state. lineage. group. the index where it ends } of the first four of someBackups, which are as usableBackups tells them."
	^ ((someBackups copyFrom: 1 to: (someBackups size min: 4)) collect: [ :each | (each copyFrom: 1 to: 5) asArray ]) asArray
]

{ #category : #retention }
TesseraLineages class >> wordsForBackups: someRows of: aCount [
	"someRows (rowsOf:) of aCount backups, in words."
	^ (someRows inject: '' into: [ :words :each |
		(words isEmpty ifTrue: [ words ] ifFalse: [ words , ', ' ]) , (TesseraTce hexOf: each first) , ((each at: 2) isNil ifTrue: [ ' (recovered, group ' ] ifFalse: [ ' (by ' , (each at: 2) utf8Decoded , ', group ' ]) , (each at: 4) printString , ' of lineage ' , (each at: 3) printString , ', through entry ' , each last printString , ')' ])
		, (aCount > someRows size ifTrue: [ ' and ' , (aCount - someRows size) printString , ' more' ] ifFalse: [ '' ])
]

{ #category : #retention }
TesseraLineages >> leftBy: aNumber [
	"What giving up the body of lineage aNumber leaves, or left where that is done: { aNumber. the homes that have not said that they know what became of every request of it. those that are lost, and that it alone may show. of the backups that are not known to hold it four at most (rowsOf:). how many there are }; none of them where nothing was kept."
	| lacking |
	(surrendered includesKey: aNumber) ifTrue: [ ^ surrendered at: aNumber ].
	(self mayBeKeptOf: aNumber) ifFalse: [ ^ { aNumber. #(). #(). #(). 0 } ].
	lacking := self backupsLacking: aNumber.
	^ { aNumber. ((self homesOpenIn: aNumber) collect: [ :each | each last ]) asArray. self homesLostSince: aNumber. self rowsOf: lacking. lacking size }
]

{ #category : #retention }
TesseraLineages >> needs [
	"{ the lineage. the homes to ask about it (homesOpenIn:), none while a restoration is under way. why what its machines kept is not given up now, or may still be needed, in words, or nil. how many backups that may be restored are not known to hold what was settled, whatever the policy } for each fenced lineage whose body is kept, and of whose machines something may be left."
	^ ((self fenced select: [ :each | each hasBody and: [ self mayBeKeptOf: each number ] ]) collect: [ :each | | stop |
		stop := self restorationThatMayNeed: each number.
		{ each number. stop isNil ifTrue: [ self homesOpenIn: each number ] ifFalse: [ #() ]. stop ifNil: [ self needOf: each number ]. (self backupsLacking: each number) size } ]) asArray
]

{ #category : #retention }
TesseraLineages >> lostTo: aRow [
	"The lineages whose body is given up, and whose machines a group that began from the backup aRow, as usableBackups tells it, might have had to read (mayBackup:need:by:): what it lacks, it could not find out from them any more. One may be registered after the body was given up, since a node that cannot reach me tries again later."
	^ ((self fenced select: [ :each | each hasBody not and: [ (self mayBeKeptOf: each number) and: [ self mayBackup: aRow need: each number by: self origins ] ] ]) collect: [ :each | each number ]) asArray
]

{ #category : #orders }
TesseraLineages class >> orderFrom: someBytes [
	"The order for a home that someBytes are (TesseraHome carryOut:), { 0. any bytes. n }, { 1. a report of six parts } or { 2. a KEY's bytes. a digest }; refused where they are none."
	| order |
	order := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(order isArray and: [ order size >= 2 ]) ifTrue: [
		(order first = 0 and: [ order size = 3 and: [ (order at: 2) class == ByteArray and: [ order last isInteger ] ] ]) ifTrue: [ ^ order ].
		(order first = 1 and: [ order size = 2 and: [ TesseraRecords isReport: order last ] ]) ifTrue: [ ^ order ].
		(order first = 2 and: [ order size = 3 and: [ (order at: 2) class == ByteArray and: [ order last class == ByteArray ] ] ]) ifTrue: [ ^ order ] ].
	^ TesseraAuthorityRefused new signal: 'these bytes are no order for a home'
]

{ #category : #orders }
TesseraLineages >> restored: aCallerIdentity since: aNumber [
	"Whether that caller had a part in a restoration after lineage aNumber: reserved one that came to be, fenced, recovered, said what was kept or lost, declared a baseline, or had a home commit what a reconciliation settles. What such a restoration lacks of lineage aNumber's requests, another one decides about (finding 54, T107)."
	^ restorers keys anySatisfy: [ :each | each > aNumber and: [ each <= current and: [ (restorers at: each) includes: aCallerIdentity ] ] ]
]

{ #category : #journal }
TesseraLineages >> noteRestorer: aCallerIdentity [
	(restorers at: current ifAbsentPut: [ Set new ]) add: aCallerIdentity
]

{ #category : #restoring }
TesseraLineages >> withdrawalOf: aNumber caller: aCallerIdentity key: aKey at: aReading [
	"The record that withdraws the reservation of lineage aNumber before any fence (finding 51), or nil for a repeat. The present lineage goes on as it did; the number is not given out again."
	(self isDone: { 130. aNumber } caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	reserved = aNumber ifFalse: [ ^ self refuse: 'lineage ' , aNumber printString , ' is not reserved' ].
	^ { 130. aReading. aCallerIdentity. aKey. aNumber }
]

{ #category : #journal }
TesseraLineages >> applyWithdrawal: aRecord [
	lineages removeKey: reserved.
	restorers removeKey: reserved ifAbsent: [ nil ].
	reserved := nil.
	self noteAct: { 130. aRecord at: 5 } of: aRecord
]

{ #category : #orders }
TesseraLineages >> orderOf: anOrder bytes: someBytes for: aHome in: aGroup caller: aCallerIdentity key: aKey byBothRights: aBoolean at: aReading [
	"The record of anOrder, which someBytes encode (TesseraLineages class orderFrom:), before aHome of group aGroup is given it; nil for one that changes nothing, and for a repeat under its key. The same order under another key is recorded as well: it is given to the home again, and the key names it from then on. A decision is refused where another one stands about that request (decisionAbout:); the same may be given again, as to a home that began from a state before it. aBoolean: whether the caller decides about what a restoration lost in which it had a part, as the deployment has declared that it may."
	| row digest |
	anOrder first = 0 ifTrue: [ ^ nil ].
	digest := TesseraSha384 digestOf: someBytes.
	(self isDone: { 129. current. aGroup. aHome. digest } caller: aCallerIdentity key: aKey) ifTrue: [ ^ nil ].
	row := anOrder first = 1
		ifTrue: [ { aCallerIdentity. current. aGroup. aHome. 1. nil. anOrder last at: 4. digest. false } ]
		ifFalse: [ { aCallerIdentity. current. aGroup. aHome. 2. anOrder at: 2. anOrder last. digest. aBoolean } ].
	anOrder first = 2 ifTrue: [ (self decisionAbout: (anOrder at: 2)) ifNotNil: [ :its | (its at: 7) = anOrder last ifFalse: [
		^ self refuse: 'it was decided about that request already, by ' , its first utf8Decoded , ' in lineage ' , (its at: 2) printString ] ] ].
	^ { 129. aReading. aCallerIdentity. aKey } , (row copyFrom: 2 to: 9)
]

{ #category : #orders }
TesseraLineages >> orders [
	"Every order that a home was given, { caller. lineage. group. home. kind. the KEY it is about, as bytes, or nil. the digest of its evidence. the digest of the order. whether the caller used both rights, as declared. whether its home is known to have carried it out, which is asked of decisions alone } each, the oldest first. Nothing drops one."
	^ (1 to: orders size) asArray collect: [ :i | ((orders at: i) asArray copyWith: (confirmed includes: i)) asReadOnlyCopy ]
]

{ #category : #orders }
TesseraLineages >> decisionAbout: someKeyBytes [
	"The first decision about that request which its home is known to have carried out, as orders tells it, or nil. It stands in every later lineage (finding 54): a home that began from a state before it does not know it, and nobody decides anew. One that was only ordered is none yet: the home may refuse it, and of two that were ordered it takes the one that reaches it first."
	^ (decisions at: someKeyBytes ifAbsent: [ nil ]) ifNotNil: [ :i | orders at: i ]
]

{ #category : #orders }
TesseraLineages >> decisionsAbout: aHome from: aNumber [
	"{ the decisions about requests of aHome among my orders from the aNumber-th on, { the KEY as bytes. the caller. the lineage. the digest of the reason. whether both rights were used. whether the home is known to have carried it out } each, 500 at most. the number of the order to go on from, or nil }. Orders are only ever added, so that no page leaves one out."
	| found |
	found := OrderedCollection new.
	(aNumber max: 1) to: orders size do: [ :i | | each |
		each := orders at: i.
		((each at: 5) = 2 and: [ (each at: 4) = aHome ]) ifTrue: [
			found size = 500 ifTrue: [ ^ { found asArray. i } ].
			found add: { each at: 6. each first. each at: 2. each at: 7. each at: 9. confirmed includes: i } asReadOnlyCopy ] ].
	^ { found asArray. nil }
]

{ #category : #orders }
TesseraLineages >> confirmationOfOrder: aDigest for: aHome in: aGroup at: aReading [
	"The record that aHome of group aGroup carried the decision with that order's digest out, as one of the group's machines says; nil where that is known, since the word of it may come twice, and where no such decision of the current lineage was ordered. Only what was done is recorded, and never that something was not: such a word may come late, twice or not at all, and be wrong by then."
	| place |
	place := { current. aGroup. aHome }.
	((self ordersOf: aDigest in: place) anySatisfy: [ :i | confirmed includes: i ]) ifTrue: [ ^ nil ].
	(self unconfirmed: aDigest in: place) isEmpty ifTrue: [ ^ nil ].
	^ { 131. aReading. current. aGroup. aHome. aDigest }
]

{ #category : #orders }
TesseraLineages >> confirmationOfDecision: someKeyBytes because: aDigest by: aHome at: aReading [
	"The record that aHome, whose list of findings tells it so, decided about that request for the reason with that digest, where the word of it never came: in whatever lineage it was ordered, for a home goes on with what its state holds. nil where a decision stands already, and where none such was ordered."
	(self decisionAbout: someKeyBytes) isNil ifFalse: [ ^ nil ].
	orders size to: 1 by: -1 do: [ :i | | each |
		each := orders at: i.
		((each at: 6) = someKeyBytes and: [ (each at: 7) = aDigest and: [ (each at: 4) = aHome ] ]) ifTrue: [
			^ { 131. aReading. each at: 2. each at: 3. aHome. each at: 8 } ] ].
	^ nil
]

{ #category : #orders }
TesseraLineages >> unconfirmed: aDigest in: aPlace [
	"Those of them (ordersOf:in:) of which it is not known that they were carried out."
	^ (self ordersOf: aDigest in: aPlace) reject: [ :i | confirmed includes: i ]
]

{ #category : #orders }
TesseraLineages >> ordersOf: aDigest in: aPlace [
	"The numbers of the decisions with that order's digest at aPlace, { lineage. group. home }."
	^ (1 to: orders size) asArray select: [ :i | | each |
		each := orders at: i.
		(each at: 8) = aDigest and: [ (each at: 5) = 2 and: [ { each at: 2. each at: 3. each at: 4 } = aPlace ] ] ]
]

{ #category : #journal }
TesseraLineages >> applyConfirmedOrder: aRecord [
	"Of several orders of the same decision the last: whoever gave an earlier one may have been refused, and may not decide any more."
	| found |
	found := self unconfirmed: (aRecord at: 6) in: { aRecord at: 3. aRecord at: 4. aRecord at: 5 }.
	found isEmpty ifTrue: [ ^ self ].
	confirmed add: found last.
	decisions at: ((orders at: found last) at: 6) ifAbsentPut: [ found last ]
]

{ #category : #journal }
TesseraLineages >> applyOrder: aRecord [
	orders add: ({ aRecord at: 3 } , (aRecord copyFrom: 5 to: 12)) asReadOnlyCopy.
	(aRecord at: 8) = 1 ifTrue: [ self noteRestorer: (aRecord at: 3) ].
	self noteAct: { 129. aRecord at: 5. aRecord at: 6. aRecord at: 7. aRecord at: 11 } of: aRecord
]

{ #category : #leases }
TesseraLineages >> checkLeaseOf: aPlace at: aReading [
	"Whether a voter of the current lineage may ask for a lease: always in one that starts from no backup. Otherwise not before the wait after the old lineage's last lease has ended (§6.4.3: no activation before), and only once the backup was confirmed to its storage; on another one it gets none, as ever (TesseraAuthority isOfAnotherStorage:)."
	| group |
	group := self current groupNumbered: aPlace first.
	(group at: 3) isNil ifTrue: [ ^ self ].
	aReading < self activationAt ifTrue: [ ^ self refuse: 'no lease in lineage ' , current printString , ' yet: one of the old lineage may still be in force' ].
	(self storageOf: aPlace) isNil ifTrue: [ ^ self refuse: 'that voter has installed no backup' ]
]

{ #category : #journal }
TesseraLineages >> apply: aRecord guardEndsAt: aReadingOrNil [
	"The change aRecord stands for, as it is made or replayed (my class comment lists the numbers); aReadingOrNil is the reading at which the last lease given in the current lineage has surely run out."
	| number |
	number := aRecord first.
	number = 120 ifTrue: [ ^ self applyRegistration: aRecord ].
	number = 121 ifTrue: [ ^ self applyDestruction: aRecord ].
	number = 122 ifTrue: [ ^ self applyReservation: aRecord ].
	number = 123 ifTrue: [ ^ self applyFence: aRecord guardEndsAt: aReadingOrNil ].
	number = 124 ifTrue: [ ^ self applyBaseline: aRecord ].
	number = 125 ifTrue: [ ^ self applySurrender: aRecord ].
	number = 126 ifTrue: [ ^ self applyConfirmation: aRecord ].
	number = 127 ifTrue: [ ^ self applyRecovery: aRecord ].
	number = 128 ifTrue: [ ^ self applyKeeping: aRecord ].
	number = 129 ifTrue: [ ^ self applyOrder: aRecord ].
	number = 130 ifTrue: [ ^ self applyWithdrawal: aRecord ].
	number = 131 ifTrue: [ ^ self applyConfirmedOrder: aRecord ].
	number = 132 ifTrue: [ retention := self class retentions at: aRecord last. ^ self ].
	number = 133 ifTrue: [ settled at: (aRecord copyFrom: 3 to: 6) asArray asReadOnlyCopy put: aRecord last. ^ self ].
	^ TesseraLogFault new signal: 'no record of a lineage ' , number printString
]

{ #category : #journal }
TesseraLineages >> applyRegistration: aRecord [
	backups at: (aRecord at: 6) put: { aRecord at: 3. aRecord at: 4. aRecord at: 5. aRecord at: 7. (aRecord at: 8) collect: [ :each | each asReadOnlyCopy ]. false } asReadOnlyCopy
]

{ #category : #journal }
TesseraLineages >> applyDestruction: aRecord [
	| held |
	held := backups at: (aRecord at: 7).
	backups at: (aRecord at: 7) put: ((held copyFrom: 1 to: 5) asArray copyWith: true) asReadOnlyCopy.
	self noteAct: { 121. aRecord at: 7 } of: aRecord
]

{ #category : #journal }
TesseraLineages >> applyReservation: aRecord [
	| groups |
	reserved notNil ifTrue: [
		lineages removeKey: reserved.
		restorers removeKey: reserved ifAbsent: [ nil ] ].
	reserved := aRecord at: 5.
	nextNumber := reserved + 1.
	groups := (aRecord at: 9) collect: [ :each | { each first. (each at: 2) asReadOnlyCopy. (each at: 3) asReadOnlyCopy } asReadOnlyCopy ].
	lineages at: reserved put: (TesseraLineage number: reserved mechanisms: (aRecord at: 7) asReadOnlyCopy epoch: (aRecord at: 8) groups: groups asReadOnlyCopy lease: (aRecord at: 10) * 1000 declared: false).
	restorers at: reserved put: (Set with: (aRecord at: 3)).
	self noteAct: { 122. aRecord at: 6. ((aRecord at: 9) collect: [ :each | { each first. each at: 2. (each at: 3) at: 3 } ]) asArray } of: aRecord
]

{ #category : #journal }
TesseraLineages >> applyFence: aRecord guardEndsAt: aReadingOrNil [
	lineages at: current put: (self current fencedAt: (aRecord at: 7) guardEndsAt: aReadingOrNil by: (aRecord at: 8)).
	current := aRecord at: 8.
	reserved := nil.
	shown := Dictionary new.
	self noteRestorer: (aRecord at: 3).
	self noteAct: { 123. aRecord at: 5 } of: aRecord
]

{ #category : #journal }
TesseraLineages >> applyBaseline: aRecord [
	lineages at: (aRecord at: 5) put: (lineages at: (aRecord at: 5)) withBaseline.
	self noteRestorer: (aRecord at: 3).
	self noteAct: { 124. aRecord at: 5. aRecord at: 6 } of: aRecord
]

{ #category : #journal }
TesseraLineages >> applyKeeping: aRecord [
	| row |
	row := { aRecord at: 8. aRecord at: 10 } asReadOnlyCopy.
	kept at: { aRecord at: 5. aRecord at: 6. aRecord at: 7 } asReadOnlyCopy put: row.
	"One that is found later has not been looked at."
	row first > 0 ifTrue: [ examined := examined reject: [ :each | each last = (aRecord at: 5) ] ].
	self noteRestorer: (aRecord at: 3).
	self noteAct: { 128. aRecord at: 5. aRecord at: 6. aRecord at: 7. row } of: aRecord
]

{ #category : #journal }
TesseraLineages >> applySurrender: aRecord [
	lineages at: (aRecord at: 5) put: (lineages at: (aRecord at: 5)) withoutBody.
	surrendered at: (aRecord at: 5) put: ({ aRecord at: 5 } , (aRecord copyFrom: 7 to: 10)) asReadOnlyCopy.
	self noteAct: { 125. aRecord at: 5 } of: aRecord
]

{ #category : #journal }
TesseraLineages >> applyConfirmation: aRecord [
	storages at: { aRecord at: 5. aRecord at: 6. aRecord at: 3 } asReadOnlyCopy put: (aRecord at: 4)
]

{ #category : #checking }
TesseraLineages >> isDone: anAct caller: aCallerIdentity key: aKey [
	"Whether the caller's request under aKey was carried out before, as anAct; one that carried out another act is refused (§6.3: a keyed request)."
	| done |
	done := acts at: { aCallerIdentity. aKey } ifAbsent: [ ^ false ].
	done first = (TesseraTce encode: anAct) ifTrue: [ ^ true ].
	^ self refuse: 'the key names another request'
]

{ #category : #checking }
TesseraLineages >> lineageOfAct: aKey caller: aCallerIdentity [
	"The number of the lineage that the caller's act under aKey was about: the one it reserved, where it reserved one."
	^ (acts at: { aCallerIdentity. aKey }) last
]

{ #category : #checking }
TesseraLineages >> noteAct: anAct of: aRecord [
	"The act that the caller's key, the third and fourth element of aRecord, names from now on, as its encoding, with the lineage it was about, the fifth."
	acts at: { aRecord at: 3. aRecord at: 4 } asReadOnlyCopy put: { TesseraTce encode: anAct. aRecord at: 5 } asReadOnlyCopy
]

{ #category : #checking }
TesseraLineages >> refuse: aString [
	^ TesseraAuthorityRefused new signal: aString
]

{ #category : #accessing }
TesseraLineages >> all [
	"Every lineage, a reserved one among them, ascending."
	^ ((lineages keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | lineages at: each ]) asArray
]

{ #category : #backups }
TesseraLineages >> usableBackups [
	"{ digest. machine. lineage. group. the index its position names. its homes' numbers } of each registered backup that is not destroyed, the newest first by lineage and index."
	| found |
	found := OrderedCollection new.
	backups keysAndValuesDo: [ :digest :held |
		held last ifFalse: [ found add: { digest. held first. held at: 2. held at: 3. (held at: 4) first. ((held at: 5) collect: [ :home | home first ]) asArray } ] ].
	^ (found asArray sorted: [ :a :b | (a at: 3) > (b at: 3) or: [ (a at: 3) = (b at: 3) and: [ (a at: 5) >= (b at: 5) ] ] ])
]
