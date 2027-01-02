"I am one TESSERA node's loop (the TESSERA session's TM3 design, slice 3c): I own everything of the node that blocks — its voter (TesseraRaftNode) over its store (a TesseraFileStore over the process's data directory), the connections of its machine (TesseraConnections) and its deadlines — and I run in the one process that holds them (a connection is its process's, WS-MV3b), never in an actor, whose waiting turn would block its mailbox. Each pass (pass) answers the questions on my inbox — the home replica's port (TesseraNodeLogPort) and a controller put them there —, steps the connections, reads every whole frame that the peers' channels hold and steps the voter on each message, fires the voter's deadlines, performs what the voter asks — a message written as a frame (TesseraPeerWire) on my channel to that peer, the home's waiting proposal answered on its reply cell once the voter committed it ({ index. term }) or left leadership first (#lost), the home told when the voter is elected (led) —, keeps a channel to every peer (TesseraKeptLink), wakes the home where it asked to be woken (wake:) — a wake of the ledger's schedule that falls due while the home's proposal waits going on that proposal's reply cell, where the waiting turn takes it, since a tick may be proposed while an entry of the home is unresolved (wakeWaitingProposal:; §1.2; TM5's slice 5e5a) —, and tells the home to apply what the voter committed (applyThrough:, §2.2). A message to a peer to which no channel of mine is open is lost, as Raft allows: the voter sends again; so is one beyond the frame bound, such as a checkpoint larger than a frame, which I note (#unsent). The home's ticks and inclusion records (§1.5) are appended by the voter as leader, which takes its commit index and then my monotonic clock's reading in microseconds (proposeTick:into:, proposeInclusion:into:); nobody waits for their commit, and the home is answered the position each was appended at, or nil, so that the entry it proposes next names the revision it will be applied at (TesseraHome nextRevision; TM5's slice 5e5a). The home's full checkpoints (TM4's slice 4b) go to the voter's store on its question; after an inclusion record the store drops its log's prefix through the cut (#compactThrough, TM4's slice 4b2), committed entries some of which are gone are answered #compacted, and a leader's checkpoint the voter installs in place of entries is noted (#installed). Time is milliseconds since I started; timing is the voter's { electionMin. electionMax. heartbeat. batch } in milliseconds, the batch small enough that an append of entries at the entry bound fits a frame. stop answers the waiting proposal #lost, sets the life cell to 2 — so that the home's port answers its questions itself from then on and never waits on a loop that is gone —, answers what is still on the inbox, detaches the voter from its store and closes every connection. run: runs loops pass after pass until each is stopped, resting between two until a connection of one has something or one has something due (restMillis): one in a node's process, three in one process for a test in one image.

The voters speak over channels (§6.5.4; TM7's slice 7d): my owner gives me, before I listen, the connections of my machine, which is certified as a replica of my group, and the machine identity of every voter (connections:machines:group:). I open one channel to each peer, on which I send alone, and accept one from each, on which I read alone; a new one from a voter takes the place of its older one, whose other end may have been gone for long. Where this machine or the peer shows a later credential than a channel was opened under, the channel's successor opens beside it first (slice 7g). A peer's machine says which voter it is, and a message that names another voter as its sender ends the channel.

What keeps my machine's credential current (keeper:, TesseraCredentialKeeper; slice 7f) uses my connections, and I step it in each pass. What the machine trusts may change in any of these steps: a floor met on a channel, a renewal, the authority's next credential. Before anything goes to a home or to my voter's lease holder, both have been told of it (tellTrust; slice 7g): the homes the floor and the authority's credentials that stand (TesseraHome trustIs:), the holder the same (TesseraLeaseHolder floor:credentials:), which drops a lease whose signer the floor refuses, so that my voter stops there and asks for another in the same pass (§6.4.3 L1720). A home that could not be told, its mailbox full, gets nothing else before it is (untold). The Task that serves my node's callers hears the same (sharing:, TesseraSharedTrust).

Under fencing mechanism 3 (§6.4.3; TM4's slice 4f4) my owner gives me, before I start, my voter's lease holder and the identity authority's machine and port (lease:authority:port:): the holder becomes my voter's fence and reads the clock that counts through sleep afresh whenever it is asked (TesseraLeaseHolder timer:, hood item H13; L2723). Each pass, after my peers' frames and before the voter's deadlines, I read what the authority sent on my channel to it (readAuthority): a grant the holder takes (take:) makes the voter validate what it holds durably (revalidate), so that a voter whose lease had lapsed reports again at once; a further range of the home's reservations goes to the home (rangeGranted:; TM4's slice 4f5), the answer to a request the home put on my inbox (#wantRange) that I sent on the same channel (askRange:), or lost with it; the runs closed at the authority go to the home as a simulated world gives them (worldCertified:, which ends the home's leadership where a closure's commit finds it lost; TM6's slices 6c and 6k2); a refusal is noted. After the voter's actions I take the holder's validations, which no oracle reads in a process (counted for status), and, once its due time has come, send the request the holder has due (serviceLease) — a new one, or a repeat under the same ID on Appendix A's backoff — on my channel to the authority, which I keep as I keep my peers'; a request is asked of the holder only while that channel is open, and one lost with it is repeated on the holder's backoff. Without a holder I am TM3's plain loop. status's ninth element is { live. milliseconds remaining. validations } under a holder, nil without one.

Several homes of my group (TM5's slice 5i1): homes holds { home ID. replica } for each home whose replica runs on my node, in the order the homes opened (address:peers:group:store:homes:timing:); a node of one home holds { nil. replica }, which takes every question as its one home's (address:peers:group:store:home:timing:). Each home has at most one waiting proposal (pending, by the home its proposal names; §1.2, one unresolved entry per home), so that a proposal of one home leaves another's waiting: a commit answers each whose entry it reached, leaving leadership answers them all #lost. applyThrough: and led go to every replica; a wake to the replica whose port asked for it (TesseraNodeLogPort home), or onto that home's waiting proposal alone; a further range to the home the authority's answer names (replicaOf:). The store is told the homes (TesseraFileStore homes:), so that a compaction keeps what each of them still needs.

Staging across the homes of my node (TM5's slice 5i2, T52): my replicas take their turns as a simulated group's do (TesseraHome worldServe:, worldFetched:token:, worldObserved:token:, worldLookedUp:token:, worldWake:), a home whose queue still holds ready groups asking for its next turn through its port (#serve; TesseraNodeLogPort yieldServing:), and I never wait on a replica. A stager's fetch (#fetch) goes to my replica of the fetched object's home as a delivery ({ fetch. #fetch:. { #stager. replica. token. supplier } }), whose answer the supplier's port signs as supplier — under the credential of my machine as a replica of my group, with its key, as my connections' trust holds them now — and sends to the stager; a request for observations of publication (#observe) goes to my replica of the observed home as a delivery, its answer carrying the same credential. A lookup (#lookUp) waits in lookups, { home. token. oids } each, until the authority answers it on my channel to it, and goes again on each new one; its answer goes to the home it names as a TesseraLookupAnswer, with what the channel says of the machine that answered. #groupOf answers my group's number for a home I run a replica of, nil for any other. #rangeOf answers the record { home. low. high } of the first reservation of OIDs of a home of my deployment that holds an OID, from the records my owner gives me before I start (ranges, firstRanges:; TESSERA v1.6, slice 5m), nil for any other OID: what a replica routes a declared OID by before it looks it up at the authority (§1.2 rule 5, L453).

The non-production journal's process (TM6's slice 6k2; TESSERA §6.4.5 L1789): where my owner gives me its machine and port before I start (journal:port:), a home's call to the test journal or the test recipient (#wantDispatch, its port's wantDispatch:) goes on my channel to that role of the process (TesseraJournalLink), whose answers I give each pass, after the authority's, to the home they name as a simulated world gives them (worldDispatched:). Without a journal, or while its process cannot be reached, every call is answered #(#unavailable), and a call outstanding on a channel that ends is answered #(#lost), so that no effect stays busy at its leader."
Class {
	#name : #TesseraNodeLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'id', 'peers', 'group', 'raft', 'homes', 'inbox', 'life', 'connections', 'machines', 'groupNumber', 'ports', 'outgoing', 'random', 'origin', 'pending', 'notified', 'stopped', 'events', 'wakes', 'holder', 'authority', 'leaseDueAt', 'validations', 'lookups', 'ranges', 'journalLinks', 'paused', 'keeper', 'sharing', 'toldTrust', 'untold', 'teller', 'going', 'arriving', 'number', 'stirredAt', 'registering', 'showing', 'showDueAt', 'ordersDueAt' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraNodeLoop class >> address: anAddress peers: someIds group: aGroup store: aStore home: aHome timing: anArray [
	"The loop of the node anAddress names (its id, inbox and life cell), with its peers' ids, over aStore, telling aHome (an actor's reference, or nil) what commits: a node of one home (address:peers:group:store:homes:timing:)."
	^ self address: anAddress peers: someIds group: aGroup store: aStore homes: (aHome isNil ifTrue: [ #() ] ifFalse: [ { { nil. aHome } } ]) timing: anArray
]

{ #category : #bounds }
TesseraNodeLoop class >> backoffMillis [
	"How long after an attempt to connect to a peer, or a connection that failed, the next attempt waits."
	^ 250
]

{ #category : #bounds }
TesseraNodeLoop class >> connectMillis [
	"How long a connection of this process may take to be made (TesseraKeptLink connectMillis); no loop waits for it."
	^ TesseraKeptLink connectMillis
]

{ #category : #bounds }
TesseraNodeLoop class >> defaultTiming [
	"Elections after 2 to 4 s, heartbeats every 100 ms, at most 8 entries an append: the port's values for nodes on one machine (Appendix A gives none). Raft wants a round with its durable writes well inside the election timeout; under leases every durable write is followed by a validation whose record is synced too (§6.4.3, L1697), and a group whose three nodes start again at once spends passes of more than a second catching up on a debug build (TM4's slice 4f4, measured 2026-12-03), where 400 to 800 ms let one election follow another for a minute. A leader that no majority answers steps down after 41 heartbeats (TesseraRaftNode quorumRounds; TM7's slice 7m)."
	^ #(2000 4000 100 8)
]

{ #category : #bounds }
TesseraNodeLoop class >> passMillis [
	"The shortest time between the starts of two passes, and how often a loop looks while something is under way (restMillis)."
	^ 5
]

{ #category : #bounds }
TesseraNodeLoop class >> quietMillis [
	"The longest rest of a loop at which nothing is under way. A question that another process of the node puts on an inbox ends no rest, so that the first one after a quiet time lies there for as long as this. Longer rests cost the first request more and spare hardly anything (ADR-T01's last notes)."
	^ 25
]

{ #category : #bounds }
TesseraNodeLoop class >> stirredMillis [
	"How long after a question on its inbox or a message to a home a loop looks every passMillis: what a home does then asks the loop again, mostly at once."
	^ 1000
]

{ #category : #running }
TesseraNodeLoop class >> run: someLoops [
	"Start the loops, then run them pass after pass until each is stopped; answer how many passes ran. A pass is followed by a rest, which ends as soon as a connection of a loop has something, and else when the first loop has something due (restMillis): after quietMillis at the latest, when the inboxes are looked at again, and no sooner than passMillis after the pass began. The clock is read once for it: read twice, a pass that ends at its limit could ask for a rest of less than no time. However the run ends — a failure, a cancellation — every loop is stopped, so that no home's port waits on a loop that is gone."
	| var passes |
	passes := 0.
	[ someLoops do: [ :each | each start ].
	[ someLoops allSatisfy: [ :each | each isStopped ] ] whileFalse: [ | began rest |
		began := SystemClock monotonicMillis.
		someLoops do: [ :each | each isStopped ifFalse: [ each pass ] ].
		passes := passes + 1.
		rest := ((someLoops reject: [ :each | each isStopped ]) inject: self quietMillis into: [ :least :each | least min: each restMillis ]) max: self passMillis - (SystemClock monotonicMillis - began).
		rest > 0 ifTrue: [ TesseraConnections wait: (someLoops collect: [ :each | each connections ]) millis: rest ] ] ]
		ensure: [ someLoops do: [ :each | each isStopped ifFalse: [ each stop ] ] ].
	^ passes
]

{ #category : #inbox }
TesseraNodeLoop >> answer: aQuestion into: someActions [
	"One question { selector. arguments. reply cell }: answered on its cell at once, a proposal once the voter resolves it, a tick and an inclusion record with the position the voter appended them at, or nil (TM5's slice 5e5a: the home counts its entries appended ahead of the slot); a wake, a compaction, a request for a further range and one for certification (TM6's slice 6c) have no cell. Committed entries some of which a compacted prefix took are answered #compacted, so that the home goes on from its voter's checkpoint (TM4's slice 4b2), and so are a home's blocks after an index (TesseraRaftNode blocksOf:after:); whether the log holds an entry of a home after an index is answered yes then (holdsEntryOf:after:except:). A stored checkpoint is asked for by home (TM5's slice 5a1); a wake names its home where the node runs several (TM5's slice 5i1). A home's request for its next turn (#serve), a stager's fetch, request for observations and lookup (#fetch, #observe, #lookUp) have no cell either, and #groupOf is answered at once (TM5's slice 5i2), as #rangeOf is (TESSERA v1.6, slice 5m). A home's reservation within its group's outbox quota, its report of its applied backlog and the release of its reservation (#reserveOutbox, #reportOutbox, #releaseOutbox; TM6's slice 6i) are answered at once by the voter's account. A home's call to the non-production journal's process (#wantDispatch; TM6's slice 6k2) has no cell: its answer comes to the home as worldDispatched: (wantDispatch:)."
	| selector arguments cell |
	selector := aQuestion first.
	arguments := aQuestion at: 2.
	cell := aQuestion at: 3.
	selector = #stop ifTrue: [ ^ self stop ].
	selector = #propose ifTrue: [ ^ self propose: arguments reply: cell into: someActions ].
	selector = #tick ifTrue: [ ^ self reply: (self proposeTick: arguments first into: someActions) to: cell ].
	selector = #inclusion ifTrue: [ ^ self reply: (self proposeInclusion: arguments first into: someActions) to: cell ].
	selector = #wake ifTrue: [ ^ self wakeAfter: arguments first token: (arguments at: 2) home: (arguments size > 2 ifTrue: [ arguments at: 3 ] ifFalse: [ nil ]) ].
	selector = #wantRange ifTrue: [ ^ self askRange: arguments first ].
	selector = #wantCertification ifTrue: [ ^ self askCertification: arguments first ].
	selector = #settled ifTrue: [ ^ self fetchOrders: arguments first ].
	selector = #wantDispatch ifTrue: [ ^ self wantDispatch: arguments first ].
	selector = #serve ifTrue: [ ^ self tellHome: arguments first selector: #worldServe: arguments: { #() } ].
	selector = #fetch ifTrue: [ ^ self fetch: arguments ].
	selector = #observe ifTrue: [ ^ self observe: arguments ].
	selector = #lookUp ifTrue: [ ^ self lookUp: arguments ].
	selector = #groupOf ifTrue: [ ^ self reply: (self groupOf: arguments first) to: cell ].
	selector = #rangeOf ifTrue: [ ^ self reply: (self rangeOf: arguments first) to: cell ].
	selector = #reserveOutbox ifTrue: [ ^ self reply: (self guarded: [ raft reserveOutbox: arguments first home: (arguments at: 2) quota: (arguments at: 3) ] otherwise: #notLeader) to: cell ].
	selector = #reportOutbox ifTrue: [
		raft reportOutbox: arguments first home: (arguments at: 2).
		^ self reply: true to: cell ].
	selector = #releaseOutbox ifTrue: [
		raft releaseOutbox: arguments first.
		^ self reply: true to: cell ].
	selector = #compactThrough ifTrue: [
		"Of several homes one's checkpoint is seldom as late as the other's: what every one covers goes, and never nothing for want of the rest. A node of one home was not given its ID."
		^ [ (arguments at: 2) isNil
			ifTrue: [ raft store compactThrough: arguments first by: 1 ]
			ifFalse: [ raft store compactThrough: arguments first home: (arguments at: 2) by: 1 ] ]
			on: TesseraStoreRefused, TesseraLogFault
			do: [ :e | e return: nil ] ].
	selector = #status ifTrue: [ ^ self reply: self status to: cell ].
	selector = #leaderTerm ifTrue: [ ^ self reply: (self guarded: [ raft isLeader ifTrue: [ raft term ] ifFalse: [ #notLeader ] ] otherwise: #notLeader) to: cell ].
	selector = #leaderHint ifTrue: [ ^ self reply: raft leader to: cell ].
	selector = #committedIndex ifTrue: [ ^ self reply: raft commitIndex to: cell ].
	selector = #entriesFrom ifTrue: [
		^ self reply: ([ (raft committedEntriesFrom: arguments first) asReadOnlyCopy ]
			on: TesseraLogFault
			do: [ :e | e return: ((e isKindOf: TesseraLogCompacted) ifTrue: [ #compacted ] ifFalse: [ #() ]) ]) to: cell ].
	selector = #blocksAfter ifTrue: [
		^ self reply: ([ (raft blocksOf: arguments first after: (arguments at: 2)) asReadOnlyCopy ]
			on: TesseraLogFault
			do: [ :e | e return: ((e isKindOf: TesseraLogCompacted) ifTrue: [ #compacted ] ifFalse: [ #() ]) ]) to: cell ].
	selector = #holdsEntry ifTrue: [
		^ self reply: ([ raft holdsEntryOf: arguments first after: (arguments at: 2) except: (arguments at: 3) ]
			on: TesseraLogFault
			do: [ :e | e return: (e isKindOf: TesseraLogCompacted) ]) to: cell ].
	selector = #storeCheckpoint ifTrue: [
		^ self reply: ([ raft store putCheckpoint: (arguments at: 1) home: (arguments at: 2) cut: (arguments at: 3) by: 1 ]
			on: TesseraStoreRefused, TesseraLogFault
			do: [ :e | e return: #refused ]) to: cell ].
	selector = #holders ifTrue: [ ^ self reply: (self guarded: [ raft holders ] otherwise: #()) to: cell ].
	selector = #storedCheckpoint ifTrue: [ ^ self reply: (self guarded: [ raft store checkpointBytesOf: arguments first ] otherwise: nil) to: cell ].
	selector = #wordOnBackup ifTrue: [ ^ self reply: (self wordOnBackup: arguments first) to: cell ].
	selector = #registerBackup ifTrue: [ ^ self registerBackup: arguments first reply: cell ].
	selector = #startOf ifTrue: [ ^ self reply: (self guarded: [ raft store startOf: arguments first ] otherwise: nil) to: cell ].
	self reply: nil to: cell
]

{ #category : #inbox }
TesseraNodeLoop >> answerGone: aQuestion [
	"A question that reached a stopped loop, answered as the port answers one to a loop that is gone."
	| selector |
	selector := aQuestion first.
	selector = #propose ifTrue: [ ^ self reply: #crashed to: (aQuestion at: 3) ].
	selector = #leaderTerm ifTrue: [ ^ self reply: #notLeader to: (aQuestion at: 3) ].
	selector = #committedIndex ifTrue: [ ^ self reply: 0 to: (aQuestion at: 3) ].
	selector = #entriesFrom ifTrue: [ ^ self reply: #() to: (aQuestion at: 3) ].
	selector = #blocksAfter ifTrue: [ ^ self reply: #() to: (aQuestion at: 3) ].
	selector = #holdsEntry ifTrue: [ ^ self reply: false to: (aQuestion at: 3) ].
	selector = #status ifTrue: [ ^ self reply: self status to: (aQuestion at: 3) ].
	self reply: nil to: (aQuestion at: 3)
]

{ #category : #proposing }
TesseraNodeLoop >> answerPendingWith: aValue [
	"Answer every home's waiting proposal aValue."
	pending keys asArray do: [ :each | self answerPendingOf: each with: aValue ]
]

{ #category : #proposing }
TesseraNodeLoop >> committed: anIndex [
	"The voter committed through anIndex: each waiting proposal whose index it reached is answered, { index. term } when the entry at its index is still its own, #lost otherwise."
	pending keys asArray do: [ :each | | waiting |
		waiting := pending at: each.
		anIndex >= waiting first ifTrue: [ | own |
			own := [ (raft store entryAt: waiting first) term = (waiting at: 2) ] on: TesseraLogFault do: [ :e | e return: false ].
			self answerPendingOf: each with: (own ifTrue: [ { waiting first. waiting at: 2 } asReadOnlyCopy ] ifFalse: [ #lost ]) ] ]
]

{ #category : #backups }
TesseraNodeLoop class >> registeringMillis [
	"How long I wait for the identity authority's word on a backup, as long as the channel on which I asked is there."
	^ 10000
]

{ #category : #backups }
TesseraNodeLoop >> wordOnBackup: someBytes [
	"{ what my machine says of the backup that someBytes describe, signed (TesseraBackupRecord wordBy:key:epoch:suite:). the credential it is signed under }, credential and key as my machine holds them now; nil where they describe none of my group in my lineage, where my voter holds no leases, and so has no authority to tell, and where the key cannot sign now: a backup is no reason to end a voter."
	| trust backup |
	holder isNil ifTrue: [ ^ nil ].
	trust := connections trust.
	backup := [ TesseraBackupRecord fromBytes: someBytes ] on: TesseraTrustRefused do: [ :e | ^ nil ].
	(backup deployment = trust deployment and: [ backup lineage = trust lineage and: [ backup group = groupNumber ] ]) ifFalse: [ ^ nil ].
	^ [ {
		backup wordBy: trust credential key: trust keyName epoch: holder servingEpoch suite: trust suite.
		trust credential signed } asReadOnlyCopy ]
			on: TesseraTrustUnavailable
			do: [ :e | e return: nil ]
]

{ #category : #backups }
TesseraNodeLoop >> registerBackup: someBytes reply: aCellReference [
	"Have the identity authority register the backup that someBytes describe, on my channel to it (§6.5.5, 'Artifacts that outlive their group'). The cell is told #registered, why it was refused, or #unreachable: at once where the question does not go out, since there is no channel, none yet or a crowded one, and once the one that carried the question has ended, since an answer comes on that one alone; else where none comes within registeringMillis. One at a time; a refusal that names no request of my voter's is taken for this one's, and whoever asked asks again, since a repeat is answered as the first."
	| word |
	registering isNil ifFalse: [ self registeredWith: #unreachable ].
	word := self wordOnBackup: someBytes.
	word isNil ifTrue: [ ^ self reply: #unreachable to: aCellReference ].
	registering := { TesseraSha384 digestOf: someBytes. aCellReference. self now + self class registeringMillis. authority link }.
	(self toAuthority: (TesseraAuthorityWire stepRequest: #register argument: { someBytes } , word key: ByteArray new)) == false ifTrue: [ self registeredWith: #unreachable ]
]

{ #category : #backups }
TesseraNodeLoop >> isRegisteringGivenUpAt: aMillis [
	"Whether nobody will answer the question that registering holds: its time is over, or the channel that carried it is not there any more, or never was."
	| link |
	link := registering at: 4.
	^ aMillis >= (registering at: 3) or: [ link isNil or: [ link isOpen not ] ]
]

{ #category : #backups }
TesseraNodeLoop >> registeredWith: anAnswer [
	| cell |
	cell := registering at: 2.
	registering := nil.
	self reply: anAnswer to: cell
]

{ #category : #connections }
TesseraNodeLoop >> connectPeers [
	"See to my channel to every peer (TesseraKeptLink): made again once its backoff has passed, and opened anew where this machine or the peer shows a later credential by now."
	outgoing do: [ :each | each stepAt: self now ]
]

{ #category : #inbox }
TesseraNodeLoop >> guarded: aBlock otherwise: aValue [
	"aBlock's value, or aValue when the voter's store has stopped it (§2.1)."
	^ aBlock on: TesseraLogFault do: [ :e | e return: aValue ]
]

{ #category : #accessing }
TesseraNodeLoop >> id [
	^ id
]

{ #category : #accessing }
TesseraNodeLoop >> isStopped [
	^ stopped
]

{ #category : #connections }
TesseraNodeLoop >> listenOn: aPort [
	"Listen at the place aPort (TesseraConnections), on loopback 0 for a port the system chooses, for the voters of my group and nobody else (§6.5.3, 'Role confinement'); answer the port."
	| others number |
	others := (peers collect: [ :each | machines at: each ]) asArray.
	number := groupNumber.
	^ connections
		listenOn: aPort
		admitting: [ :context | TesseraWireRoles admitsVoter: context group: number machines: others ]
		whenOpen: [ :link | self voterConnected: link ]
]

{ #category : #voter }
TesseraNodeLoop >> note: anEvent [
	"Keep the last 32 events for status, and tell each where I was told whom (telling:)."
	| event |
	event := ({ self now } , anEvent) asReadOnlyCopy.
	events addLast: event.
	events size > 32 ifTrue: [ events removeFirst ].
	teller isNil ifFalse: [ teller value: event ]
]

{ #category : #home }
TesseraNodeLoop >> notifyHome [
	"Tell every home replica that the log committed through the voter's commit index, once for each advance (§2.2: every replica applies the committed entries in order); where a replica's mailbox refuses the notice, the replicas are told again in a later pass (applying through an index a replica applied already changes nothing)."
	| told |
	raft commitIndex > notified ifFalse: [ ^ self ].
	told := homes allSatisfy: [ :each | self tell: each last selector: #applyThrough: arguments: { raft commitIndex } ].
	told ifTrue: [ notified := raft commitIndex ]
]

{ #category : #running }
TesseraNodeLoop >> now [
	"Milliseconds since I started."
	^ SystemClock monotonicMillis - origin
]

{ #category : #resting }
TesseraNodeLoop >> isStirred [
	"Whether something is under way that another pass moves on, and nothing but a pass: a home was told something or asked something just now (stirredMillis), a message waits for room in a home's mailbox, pieces of a checkpoint or bytes wait to go, an answer of the journal waits for its home."
	^ self now - stirredAt < self class stirredMillis or: [
		untold notEmpty or: [
			raft commitIndex > notified or: [
				going notEmpty or: [
					connections isSending or: [
						journalLinks anySatisfy: [ :each | each isStirred ] ] ] ] ] ]
]

{ #category : #resting }
TesseraNodeLoop >> restMillis [
	"How long I may rest now if no connection ends the rest before, in milliseconds, 0 or less for not at all: until the first of my deadlines — the voter's, a home's wake, the request for the lease, a channel that is made again, my connections', my keeper's —, and not at all while something is under way (isStirred). Whoever calls bounds it (TesseraNodeLoop class >> run:).
	What comes to me without a connection waits for the end of a rest: a question on my inbox, a wake among them, and a floor that the Task which serves callers met (TesseraSharedTrust). None of them is a promise about time: a wake comes after its time and not at it, and the ledger reads the clock when it ticks. No safety hangs on a rest either: whether my voter holds a live lease is asked of the holder's own clock at each write, each report and each proposal (TesseraRaftNode isPaused, validated; TesseraLeaseHolder isLive; §6.4.3), and not found out by a pass."
	| now due |
	self isStirred ifTrue: [ ^ 0 ].
	now := self now.
	due := OrderedCollection new.
	raft dueAt ifNotNil: [ :at | due add: at - now ].
	wakes do: [ :each | due add: each first - now ].
	outgoing do: [ :each | each dueAt ifNotNil: [ :at | due add: at - now ] ].
	(holder isNil or: [ raft role == #stopped ]) ifFalse: [
		authority isOpen
			ifTrue: [ due add: (leaseDueAt - holder readTimer) // 1000 ]
			ifFalse: [ authority dueAt ifNotNil: [ :at | due add: at - now ] ] ].
	keeper isNil ifFalse: [ keeper restMillis ifNotNil: [ :millis | due add: millis ] ].
	^ due inject: connections restMillis into: [ :least :each | least min: each ]
]

{ #category : #running }
TesseraNodeLoop >> pass [
	"One round: the inbox, the connections stepped, what my machine's trust learned told on, the peers' frames, the authority's grants, the journal's answers, the voter's deadlines, what the voter asked for, the lease's request, the connections to peers, the home's wakes, the home's notice."
	| actions |
	actions := OrderedCollection new.
	self serveInboxInto: actions.
	stopped ifTrue: [ ^ self ].
	connections step.
	keeper isNil ifFalse: [ keeper step ].
	sharing isNil ifFalse: [ sharing step ].
	self tellTrust.
	self readPeersInto: actions.
	self readAuthority.
	self readJournal.
	raft timeout: self now random: random into: actions.
	self proposePausedInto: actions.
	self perform: actions.
	self serviceLease.
	self showStorage.
	self askForOrders.
	self connectPeers.
	self sendPieces.
	self fireWakes.
	self notifyHome
]

{ #category : #connections }
TesseraNodeLoop >> peerPorts: anArray [
	"The port every node of the group listens on for its peers, by node id, after I was given my connections: one channel of mine to each peer, not yet tried. A port not granted (T32), and a credential of mine that no longer stands, are kept as an event."
	ports := anArray asArray.
	outgoing := Dictionary new.
	peers do: [ :peer | | kept |
		kept := TesseraKeptLink to: (machines at: peer) port: (ports at: peer) role: self role peerRole: self role over: connections.
		kept reporter: [ :why | self note: { #refused. peer. why } ].
		kept whenOpen: [ :link | raft checkpointLostTo: peer ].
		outgoing at: peer put: kept ]
]

{ #category : #voter }
TesseraNodeLoop >> perform: someActions [
	"What the voter asks for: messages to peers; a commit answers the waiting proposal; leaving leadership, or a store that stops the voter, answers it #lost; an election tells the home (led), so that waiting on elapsed time begins at the term's start (§1.5); a leader's checkpoint installed in place of entries is noted (TM4's slice 4b2). Timers need nothing: every pass fires the voter's deadlines."
	someActions do: [ :each |
		each first = #send ifTrue: [ self send: (each at: 3) to: (each at: 2) ].
		each first = #committed ifTrue: [ self committed: (each at: 2) ].
		(each first = #follower or: [ each first = #stopped ]) ifTrue: [ self answerPendingWith: #lost ].
		each first = #leader ifTrue: [ self tellHome: #led arguments: #() ].
		(#(#leader #follower #stopped #installed #restored) includes: each first) ifTrue: [ self note: (each first = #stopped ifTrue: [ { #stopped. raft store fault ifNil: [ 'its store failed' ] } ] ifFalse: [ each ]) ] ]
]

{ #category : #proposing }
TesseraNodeLoop >> propose: someArguments reply: aCellReference into: someActions [
	"The home's proposal { type. home. payload. the term it was made ready in, or nil }: appended and sent by the voter as leader of that term, answered once it resolves; #lost at once when the voter does not lead or its store refuses the entry, #exhausted at once when the store has no room left for the entry's storage class (§2.4, TesseraLogExhausted), nothing appended. A home has one unresolved entry (§1.2): one of the same home still waiting is answered #lost first; another home's waits on (TM5's slice 5i1). While a voter that leads has no live lease the proposal waits (pause:reply:)."
	| owner position |
	owner := someArguments at: 2.
	self answerPendingOf: owner with: #lost.
	position := [ raft propose: (someArguments at: 1) home: owner payload: (someArguments at: 3) term: (someArguments at: 4) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: ((e isKindOf: TesseraLogExhausted) ifTrue: [ #exhausted ] ifFalse: [ nil ]) ].
	position = #exhausted ifTrue: [ ^ self reply: #exhausted to: aCellReference ].
	position isNil ifTrue: [ ^ raft isPaused ifTrue: [ self pause: someArguments reply: aCellReference ] ifFalse: [ self reply: #lost to: aCellReference ] ].
	pending at: owner put: { position first. position last. aCellReference } asReadOnlyCopy
]

{ #category : #proposing }
TesseraNodeLoop >> pause: someArguments reply: aCellReference [
	"The home's proposal waits, nothing appended, while my voter leads without a live lease (TesseraRaftNode isPaused; §6.4.3; TM7's slice 7z): to its home it is an entry whose commit takes a moment, so that it keeps its term. It is proposed once the lease is there (proposePausedInto:), and answered #lost where the voter steps down first. Among the waiting proposals it stands at an index that no commit reaches."
	| owner |
	owner := someArguments at: 2.
	paused at: owner put: someArguments.
	pending at: owner put: { SmallInteger maxVal. 0. aCellReference } asReadOnlyCopy
]

{ #category : #proposing }
TesseraNodeLoop >> proposePausedInto: someActions [
	"Propose what waited for my voter's lease (pause:reply:), once it does not wait for one any more."
	(paused isEmpty or: [ raft isPaused ]) ifTrue: [ ^ self ].
	paused keys asArray do: [ :owner | | arguments waiting |
		arguments := paused removeKey: owner.
		waiting := pending removeKey: owner.
		self propose: arguments reply: (waiting at: 3) into: someActions ]
]

{ #category : #accessing }
TesseraNodeLoop >> raft [
	^ raft
]

{ #category : #connections }
TesseraNodeLoop >> readPeersInto: someActions [
	"The whole frames that every channel of a peer holds, at most sixteen of each, each stepped by the voter at once; a channel that ends, carries a damaged frame (§7.3), or anything but its peer's messages, is closed. On a channel that I made nobody else sends: it is read so that its end is noticed."
	connections read: connections accepted do: [ :link :payload | self receive: payload on: link into: someActions ].
	outgoing do: [ :each |
		connections read: each links do: [ :link :payload | TesseraFrameError new signal: 'a frame on a channel that carries only this node''s messages' ] ]
]

{ #category : #connections }
TesseraNodeLoop >> receive: aPayload on: aLink into: someActions [
	"A message of the channel's peer, stepped by the voter."
	| var message peer |
	message := TesseraPeerWire messageOf: aPayload.
	peer := self peerOf: aLink.
	(message notNil and: [ (message at: 3) = peer ]) ifFalse: [ ^ TesseraFrameError new signal: 'a frame that is no message of its peer' ].
	message first = #piece ifTrue: [
		message := self wholeWith: message on: aLink.
		message isNil ifTrue: [ ^ self ].
		(message at: 3) = peer ifFalse: [ ^ TesseraFrameError new signal: 'a checkpoint in pieces that is not its peer''s' ] ].
	raft receive: message from: peer at: self now random: random into: someActions
]

{ #category : #connections }
TesseraNodeLoop >> wholeWith: aPiece on: aLink [
	"The checkpoint of which aPiece is the last piece on aLink (TesseraPieces), or nil while pieces are missing. One that does not follow the piece before it leaves nothing of that checkpoint: the leader sends it again."
	| var pieces message |
	(aPiece at: 4) = 1 ifTrue: [
		(arriving keys select: [ :each | each isOpen not ]) do: [ :each | arriving removeKey: each ].
		pieces := TesseraPieces from: aPiece ]
		ifFalse: [ pieces := arriving at: aLink ifAbsent: [ nil ] ].
	(pieces notNil and: [ pieces take: aPiece ]) ifFalse: [
		arriving removeKey: aLink ifAbsent: [ nil ].
		^ nil ].
	arriving at: aLink put: pieces.
	pieces isWhole ifFalse: [ ^ nil ].
	arriving removeKey: aLink.
	message := TesseraPeerWire messageOf: pieces bytes.
	(message notNil and: [ message first = #snapshot ]) ifFalse: [ ^ TesseraFrameError new signal: 'pieces that make no checkpoint' ].
	^ message
]

{ #category : #connections }
TesseraNodeLoop >> sendCheckpoint: aMessage to: aPeer [
	"A leader's checkpoints for aPeer: as one message where they are small, else in pieces (TesseraPieces), which go one after the other as the channel takes them (sendPieces). While pieces are on their way nothing begins anew. The voter hears where they did not go."
	| bytes kept |
	(going includesKey: aPeer) ifTrue: [ ^ self ].
	bytes := TesseraPeerWire bytesOf: aMessage.
	kept := outgoing at: aPeer ifAbsent: [ nil ].
	(kept notNil and: [ kept isOpen ]) ifFalse: [ ^ raft checkpointLostTo: aPeer ].
	bytes size > TesseraPieces pieceBytes ifFalse: [
		(kept write: bytes) ifFalse: [ raft checkpointLostTo: aPeer ].
		^ self ].
	number := number + 1.
	going at: aPeer put: (TesseraPieces of: bytes number: number from: id over: kept link).
	self sendPiecesTo: aPeer
]

{ #category : #connections }
TesseraNodeLoop >> sendPieces [
	"In each pass: the next pieces of the checkpoints that are on their way."
	going isEmpty ifFalse: [ going keys do: [ :each | self sendPiecesTo: each ] ]
]

{ #category : #connections }
TesseraNodeLoop >> sendPiecesTo: aPeer [
	"The next pieces of aPeer's checkpoint, a few in a pass, each only when nothing waits on the channel, so that a heartbeat never waits behind more than one. Where the channel they were begun on is gone they are lost."
	| pieces kept |
	pieces := going at: aPeer.
	kept := outgoing at: aPeer.
	8 timesRepeat: [
		(kept isOpen and: [ pieces isOver: kept link ]) ifFalse: [
			going removeKey: aPeer.
			^ raft checkpointLostTo: aPeer ].
		kept link hasWaiting ifTrue: [ ^ self ].
		(kept write: (TesseraPeerWire bytesOf: pieces next)) ifFalse: [
			going removeKey: aPeer.
			^ raft checkpointLostTo: aPeer ].
		pieces atEnd ifTrue: [ ^ going removeKey: aPeer ] ]
]

{ #category : #inbox }
TesseraNodeLoop >> reply: aValue to: aCellReference [
	aCellReference isNil ifTrue: [ ^ self ].
	(SharedQueue on: aCellReference) nextPut: aValue
]

{ #category : #connections }
TesseraNodeLoop >> send: aMessage to: aPeer [
	"Write the message as one frame on my channel to aPeer; without an open one it is lost (the voter sends again), and a channel that fails is closed, to be made again after the backoff. A message beyond the frame bound is lost too, and noted ({ #unsent. name. peer }); no batch of entries is one (defaultTiming). A checkpoint goes its own way (sendCheckpoint:to:): one that did not go, since no channel is open or too much waits on it, goes with the voter's next heartbeat; the voter counts on one that went (slice 7p)."
	| kept |
	aMessage first = #snapshot ifTrue: [ ^ self sendCheckpoint: aMessage to: aPeer ].
	kept := outgoing at: aPeer ifAbsent: [ nil ].
	(kept notNil and: [ kept isOpen ]) ifTrue: [
		[ kept write: (TesseraPeerWire bytesOf: aMessage) ]
			on: TesseraFrameError
			do: [ :e |
				self note: { #unsent. aMessage first. aPeer }.
				e return: nil ] ]
]

{ #category : #inbox }
TesseraNodeLoop >> serveInboxInto: someActions [
	"Answer the questions waiting on the inbox, at most 64 a pass."
	64 timesRepeat: [
		(stopped or: [ inbox isEmpty ]) ifTrue: [ ^ self ].
		stirredAt := self now.
		self answer: inbox next into: someActions ]
]

{ #category : #initialization }
TesseraNodeLoop >> setAddress: anAddress peers: someIds group: aGroup store: aStore home: aHome timing: anArray [
	self setAddress: anAddress peers: someIds group: aGroup store: aStore homes: (aHome isNil ifTrue: [ #() ] ifFalse: [ { { nil. aHome } } ]) timing: anArray
]

{ #category : #running }
TesseraNodeLoop >> start [
	"Begin as a follower with an election deadline; from now on the home's port waits for my answers."
	| actions |
	life at: 1 put: 1.
	actions := OrderedCollection new.
	raft start: self now random: random into: actions.
	self perform: actions
]

{ #category : #accessing }
TesseraNodeLoop >> status [
	"{ id. role. term. commit index. leader. the peers to which a channel of mine is open. the peers whose channel to me is open. the last events. the lease: { live. milliseconds remaining. validations } or nil without a holder }, read-only at every level."
	^ { id. raft role. (self guarded: [ raft term ] otherwise: nil). raft commitIndex. raft leader.
		(((outgoing keys select: [ :each | (outgoing at: each) isOpen ]) asArray) sorted: [ :a :b | a <= b ]) asReadOnlyCopy.
		((connections accepted collect: [ :each | self peerOf: each ]) asArray) asReadOnlyCopy.
		events asArray asReadOnlyCopy.
		holder isNil ifTrue: [ nil ] ifFalse: [ { holder isLive. holder remaining // 1000. validations } asReadOnlyCopy ] } asReadOnlyCopy
]

{ #category : #running }
TesseraNodeLoop >> stop [
	"Stop: the waiting proposal answered #lost, every connection closed — the authority's and the journal's too — and nobody listening, the life cell set to 2 (the home's port answers itself from now on), what is still on the inbox answered as a gone loop answers, the voter detached from its store (which keeps what it acknowledged). Who reads the 2 may end this loop's process, as a test's runner does, so nothing that others would miss comes after it."
	stopped := true.
	self answerPendingWith: #lost.
	[ connections close ] ensure: [ life at: 1 put: 2 ].
	[ inbox isEmpty ] whileFalse: [ self answerGone: inbox next ].
	[ raft crash ] on: Error do: [ :e | e return: nil ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> fireWakes [
	"Wake each replica for every wake of it that is due (TesseraHome worldWake:, which serves the answers a staging's or a probe's deadline leaves in the queue, asking through its port for its next turn; TM5's slice 5i2); one its mailbox refuses goes again in a later pass. A wake of the ledger's schedule that falls due while its home's proposal waits goes to the waiting turn instead (wakeWaitingProposal:home:; TM5's slice 5e5a)."
	| due |
	due := wakes select: [ :each | each first <= self now ].
	due do: [ :each |
		((self wakeWaitingProposal: (each at: 2) home: (each at: 3)) or: [ self tellHome: (each at: 3) selector: #worldWake: arguments: { each at: 2 } ]) ifTrue: [ wakes remove: each ] ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> proposeTick: aHome into: someActions [
	"The home's tick (§1.5, TCK): appended by the voter as leader, which takes its commit index and then my clock's reading in microseconds, in that order; answers its position { index. term }, read-only so that it crosses to the home, or nil where nothing was appended. Nobody waits for its commit. A voter that does not lead, or whose store refuses the entry or has no room left in the readiness reserve (§2.4), appends nothing; the home's next wake asks again."
	| payload position |
	(self guarded: [ raft isLeader ] otherwise: false) ifFalse: [ ^ nil ].
	payload := TesseraHomeEntries tickHome: aHome committed: raft commitIndex reading: self now * 1000.
	position := [ raft propose: #tick home: aHome payload: (TesseraTce encode: payload) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: nil ].
	^ position ifNotNil: [ :found | found asReadOnlyCopy ]
]

{ #category : #home }
TesseraNodeLoop >> tellHome: aSelector arguments: someArguments [
	"Send every home replica aSelector without waiting (led); whether each was sent (a node without a home counts as told; a full mailbox does not)."
	^ homes inject: true into: [ :all :each | | sent |
		sent := self tell: each last selector: aSelector arguments: someArguments.
		sent and: [ all ] ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeAfter: someMicros token: aToken [
	"wakeAfter:token:home: for a node of one home."
	self wakeAfter: someMicros token: aToken home: nil
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> proposeInclusion: someFields into: someActions [
	"The home's inclusion record (INC, TesseraHomeEntries) for someFields { home. cut. C. holders }: appended by the voter as leader, which takes its commit index and then my clock's reading in microseconds, since the record carries a tick (§1.5); answers its position { index. term }, read-only, or nil where nothing was appended. Nobody waits for its commit. A store with no room left in the reclamation reserve (§2.4) takes nothing, and the home asks again."
	| payload position |
	(self guarded: [ raft isLeader ] otherwise: false) ifFalse: [ ^ nil ].
	payload := TesseraHomeEntries inclusionHome: someFields first cut: (someFields at: 2) sum: (someFields at: 3) holders: (someFields at: 4) committed: raft commitIndex reading: self now * 1000.
	position := [ raft propose: #checkpointControl home: someFields first payload: (TesseraTce encode: payload) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: nil ].
	^ position ifNotNil: [ :found | found asReadOnlyCopy ]
]

{ #category : #lease }
TesseraNodeLoop >> readAuthority [
	"What the authority sent on my channel to it, at most sixteen answers a pass, never waiting (authorityAnswered:). A channel that ends or carries what cannot be read is closed, to be made again after the backoff."
	authority isNil ifTrue: [ ^ self ].
	connections read: authority links do: [ :link :payload | self authorityAnswered: (TesseraAuthorityWire answerFrom: payload) ].
	(registering notNil and: [ self isRegisteringGivenUpAt: self now ]) ifTrue: [ self registeredWith: #unreachable ]
]

{ #category : #lease }
TesseraNodeLoop >> serviceLease [
	"After the voter's actions: the holder's validations taken (counted; no oracle reads them in a process), my channel to the authority seen to, then, once its due time has come, the request the holder has due sent on it — asked of it only while the channel is open — and its next due time noted (nextDueReading). A voter that has stopped asks for none."
	| request |
	holder isNil ifTrue: [ ^ self ].
	holder hasValidations ifTrue: [ validations := validations + holder takeValidations size ].
	authority stepAt: self now.
	authority isOpen ifFalse: [ ^ self ].
	(raft role == #stopped or: [ holder readTimer < leaseDueAt ]) ifTrue: [ ^ self ].
	request := holder requestDue.
	request isNil ifFalse: [ authority write: (TesseraAuthorityWire leaseRequest: (request , { raft store storageId }) asArray) ].
	leaseDueAt := holder nextDueReading
]

{ #category : #restoration }
TesseraNodeLoop >> askForOrders [
	"Every showingMillis, where I lead a group that was restored and is in service: what an operator ordered for one of its homes (TesseraHome worldOrdered:; TM9's slice 9g5). The right to order it is the identity authority's to know."
	(ordersDueAt isNil or: [ showing notNil or: [ raft isLeader not or: [ self now < ordersDueAt ] ] ]) ifTrue: [ ^ self ].
	(authority isNil or: [ authority isOpen not ]) ifTrue: [ ^ self ].
	self fetchOrders: nil
]

{ #category : #restoration }
TesseraNodeLoop >> fetchOrders: aResultOrNil [
	"Bring a home's result, { home. the order's digest. its bytes }, to the identity authority, if there is one, and take the next order. One whose result is lost with my channel comes again."
	| result |
	result := (aResultOrNil notNil and: [ aResultOrNil last size > (TesseraFrames maximumPayload // 2) ])
		ifTrue: [ { aResultOrNil first. aResultOrNil at: 2. TesseraTce encode: { 2. 'its result fits no frame' utf8Encoded } } ]
		ifFalse: [ aResultOrNil ].
	ordersDueAt := self now + self class showingMillis.
	self toAuthority: (TesseraAuthorityWire stepRequest: #orders argument: { groupNumber. result } key: ByteArray new)
]

{ #category : #restoration }
TesseraNodeLoop class >> showingMillis [
	"How often a node says that it runs until its lineage is in service: a sixth of the time for which the identity authority takes its word (TesseraProfile storageShownForMicros)."
	^ 10000
]

{ #category : #restoration }
TesseraNodeLoop >> showing: aStorageId [
	"Before I start, where my group began from a backup (§6.4.3; the approved formats, 7; TM9's slice 9g3): I say to the identity authority that my machine runs on the storage aStorageId, every showingMillis until the lineage is in service. It answers with its statement of the fences, which my homes need before they serve."
	showing := aStorageId.
	ordersDueAt := 0
]

{ #category : #restoration }
TesseraNodeLoop >> showStorage [
	"A voter that has stopped, on a full disk say, does not run: its place is one that the deployment is told of."
	(showing isNil or: [ raft role == #stopped or: [ self now < showDueAt or: [ authority isNil or: [ authority isOpen not ] ] ] ]) ifTrue: [ ^ self ].
	showDueAt := self now + self class showingMillis.
	self toAuthority: (TesseraAuthorityWire stepRequest: #show argument: { groupNumber. showing } key: ByteArray new)
]

{ #category : #restoration }
TesseraNodeLoop >> fencesStated: someBytes [
	"The authority's statement of the fences goes to every home that I run (TesseraHome worldFences:), and once it says that the lineage is in service I ask for it no more. A statement that my machine cannot verify now is none, as it would be for my homes; and where a home could not be told, its mailbox full, I ask again."
	| trust statement signer |
	showing isNil ifTrue: [ ^ self ].
	trust := connections trust.
	statement := TesseraStatement fromSigned: someBytes.
	signer := trust authorities detect: [ :each | each identity = statement signerIdentity ] ifNone: [ nil ].
	(signer notNil and: [ statement statementType = 4 and: [ statement lineage = trust lineage ] ]) ifFalse: [ ^ self ].
	[ statement verifiedWith: trust suite signer: signer floor: trust floor roleKind: 2 ] on: TesseraTrustRefused do: [ :e | ^ self ].
	((self tellHome: #worldFences: arguments: { someBytes }) and: [ (statement body at: 2) = 1 ]) ifTrue: [
		showing := nil.
		self note: #(#inService) ]
]

{ #category : #lease }
TesseraNodeLoop >> holder [
	"My voter's lease holder, or nil without one."
	^ holder
]

{ #category : #lease }
TesseraNodeLoop >> askRange: aRequest [
	"The home's request for a further range of its reservations, { home. kind. number. allocation incarnation } (TesseraHome askForFurtherRanges; TM4's slice 4f5), sent to the identity authority on my channel to it; its answer comes back on that channel (authorityAnswered:). Without an open one, or with one that fails, the request is lost, and the home asks again before its next turn."
	self toAuthority: (TesseraAuthorityWire rangeRequest: { aRequest first. aRequest at: 4. aRequest at: 2. aRequest at: 3 })
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeWaitingProposal: aToken [
	"wakeWaitingProposal:home: for a node of one home."
	^ self wakeWaitingProposal: aToken home: nil
]

{ #category : #'instance creation' }
TesseraNodeLoop class >> address: anAddress peers: someIds group: aGroup store: aStore homes: someHomes timing: anArray [
	"The loop of the node anAddress names, with its peers' ids, over aStore, telling the replicas of someHomes, { home ID. replica } each in the order the homes opened, what commits (TM5's slice 5i1)."
	^ self new setAddress: anAddress peers: someIds group: aGroup store: aStore homes: someHomes timing: anArray
]

{ #category : #proposing }
TesseraNodeLoop >> answerPendingOf: aHome with: aValue [
	"Answer aHome's waiting proposal aValue, if one waits."
	| waiting |
	waiting := pending at: aHome ifAbsent: [ ^ self ].
	pending removeKey: aHome.
	paused removeKey: aHome ifAbsent: [ nil ].
	self reply: aValue to: (waiting at: 3)
]

{ #category : #proposing }
TesseraNodeLoop >> pendingOf: aHomeOrNil [
	"The waiting proposal { index. term. cell } of aHomeOrNil, or nil; for nil, on a node of one home, the one that waits."
	aHomeOrNil isNil ifTrue: [ ^ pending size = 1 ifTrue: [ pending values first ] ifFalse: [ nil ] ].
	^ pending at: aHomeOrNil ifAbsent: [ nil ]
]

{ #category : #home }
TesseraNodeLoop >> replicaOf: aHomeOrNil [
	"The replica of the home aHomeOrNil on my node: of the first home for nil, and of my one home on a node of one home, whose ID I was not given; nil for a home I run no replica of."
	| found |
	homes isEmpty ifTrue: [ ^ nil ].
	(aHomeOrNil isNil or: [ homes first first isNil ]) ifTrue: [ ^ homes first last ].
	found := homes detect: [ :each | each first = aHomeOrNil ] ifNone: [ nil ].
	found isNil ifTrue: [ ^ nil ].
	^ found last
]

{ #category : #initialization }
TesseraNodeLoop >> setAddress: anAddress peers: someIds group: aGroup store: aStore homes: someHomes timing: anArray [
	id := anAddress node.
	peers := someIds asArray.
	group := aGroup.
	homes := (someHomes collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy.
	(homes notEmpty and: [ homes allSatisfy: [ :each | each first notNil ] ]) ifTrue: [
		aStore homes: ((homes collect: [ :each | each first ]) asArray sorted: [ :a :b | a <= b ]) ].
	raft := TesseraRaftNode id: id peers: peers group: aGroup store: aStore incarnation: 1 timing: anArray.
	raft isToldOfLosses: true.
	inbox := SharedQueue on: anAddress inbox.
	life := anAddress life.
	connections := nil.
	machines := #().
	groupNumber := nil.
	ports := #().
	outgoing := Dictionary new.
	going := Dictionary new.
	arriving := IdentityDictionary new.
	number := 0.
	stirredAt := self class stirredMillis negated.
	random := self class newRandom.
	origin := SystemClock monotonicMillis.
	pending := Dictionary new.
	notified := 0.
	stopped := false.
	events := OrderedCollection new.
	wakes := OrderedCollection new.
	holder := nil.
	authority := nil.
	toldTrust := nil.
	untold := #().
	leaseDueAt := 0.
	validations := 0.
	journalLinks := #().
	paused := Dictionary new.
	teller := nil.
	registering := nil.
	showing := nil.
	showDueAt := 0
]

{ #category : #home }
TesseraNodeLoop >> tell: aReplica selector: aSelector arguments: someArguments [
	"Send aReplica aSelector without waiting; whether it was sent (a full mailbox refuses it, and so do I while the replica has not been told what my machine trusts now, tellTrust)."
	(untold anySatisfy: [ :each | each == aReplica ]) ifTrue: [ ^ false ].
	stirredAt := self now.
	^ [ aReplica send: aSelector withArguments: someArguments asReadOnlyCopy.
		true ]
		on: Error
		do: [ :e | e return: false ]
]

{ #category : #home }
TesseraNodeLoop >> tellHome: aHomeOrNil selector: aSelector arguments: someArguments [
	"Send the replica of aHomeOrNil (replicaOf:) aSelector without waiting; whether it was sent (a home I run no replica of counts as told; a full mailbox does not)."
	| replica |
	replica := self replicaOf: aHomeOrNil.
	replica isNil ifTrue: [ ^ true ].
	^ self tell: replica selector: aSelector arguments: someArguments
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeAfter: someMicros token: aToken home: aHomeOrNil [
	"The replica of aHomeOrNil asks to be woken after someMicros microseconds (whole milliseconds, rounded up) with aToken. With the token { #room }, a home's request for room in the voter's store (TesseraHome askForRoom; §2.4; TM6's slice 6i2), every home whose checkpoint would give some is woken (TesseraStorageAccount homesBehindAt:after:)."
	| delay behind |
	delay := (someMicros + 999) // 1000.
	aToken first = #room ifFalse: [
		wakes add: { self now + delay. aToken. aHomeOrNil } asReadOnlyCopy.
		^ self ].
	behind := self guarded: [ raft storageAccount homesBehindAt: self now after: delay ] otherwise: #().
	behind do: [ :each | wakes add: { self now + delay. aToken. each } asReadOnlyCopy ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeWaitingProposal: aToken home: aHomeOrNil [
	"Put aToken, a wake of the ledger's schedule, { epoch. offset }, on the reply cell of aHomeOrNil's waiting proposal (pendingOf:), where its waiting turn takes it, since a tick may be proposed while an entry of the home is unresolved (§1.2, §1.5; TesseraNodeLogPort propose:home:payload:term:whileWaiting:; TM5's slice 5e5a). Whether it went: only a schedule's wake, only while that home's proposal waits and its cell is empty, so that the answer finds room; any other goes to the replica's mailbox (fireWakes)."
	| waiting cell |
	(aToken first isKindOf: Symbol) ifTrue: [ ^ false ].
	waiting := self pendingOf: aHomeOrNil.
	waiting isNil ifTrue: [ ^ false ].
	cell := SharedQueue on: (waiting at: 3).
	cell isEmpty ifFalse: [ ^ false ].
	cell nextPut: { #wake. aToken } asReadOnlyCopy.
	^ true
]

{ #category : #staging }
TesseraNodeLoop >> fetch: someArguments [
	"A stager's fetch { fetch. home. token. stager's home } (TesseraNodeLogPort fetch:home:token:supplier:; §1.2 rule 5; TM5's slice 5i2): delivered to my replica of the fetched object's home, which answers it at once from its applied prefix (TesseraHome answerFetch:), and whose port signs the answer as my machine (supplier) and sends it to the stager's replica (TesseraNodeLogPort reply:delivery:). Dropped, and noted, where I run no replica of either home: the stager's deadline ends its staging."
	| supplierReplica stager |
	supplierReplica := self replicaOf: (someArguments at: 2).
	stager := self replicaOf: (someArguments at: 4).
	(supplierReplica isNil or: [ stager isNil ]) ifTrue: [ ^ self note: { #unstaged. #fetch. someArguments at: 2 } ].
	self
		tell: supplierReplica
		selector: #worldServe:
		arguments: { { { someArguments first. #fetch:. { #stager. stager. someArguments at: 3. self supplier } asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy }
]

{ #category : #staging }
TesseraNodeLoop >> observe: someArguments [
	"A staging leader's request for observations of publication { request. home. token. stager's home } (TesseraNodeLogPort observe:home:token:; §2.3; TM5's slice 5i2): delivered to my replica of the observed home as a strict delivery (#observePublication:), which it serves in its queue where it leads (TesseraHome holdPublicationRequest:), its answer carrying my machine's credential to the stager's replica (TesseraNodeLogPort reply:delivery:). Dropped, and noted, where I run no replica of either home."
	| supplierReplica stager |
	supplierReplica := self replicaOf: (someArguments at: 2).
	stager := self replicaOf: (someArguments at: 4).
	(supplierReplica isNil or: [ stager isNil ]) ifTrue: [ ^ self note: { #unstaged. #observe. someArguments at: 2 } ].
	self
		tell: supplierReplica
		selector: #worldServe:
		arguments: { { { someArguments first. #observePublication:. { #observer. stager. someArguments at: 3. self supplier first } asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy }
]

{ #category : #staging }
TesseraNodeLoop >> lookUp: someArguments [
	"A staging leader's lookup { oids. token. stager's home } (TesseraNodeLogPort lookUp:token:; §1.2 rule 5, 'The lookup'; TM5's slice 5i2): kept until the authority answers it, and sent on my connection to the authority now where I hold one, else on the next (sendLookup:)."
	| lookup |
	lookup := { someArguments at: 3. someArguments at: 2. someArguments first } asReadOnlyCopy.
	self lookups add: lookup.
	self sendLookup: lookup
]

{ #category : #staging }
TesseraNodeLoop >> sendLookup: aLookup [
	"Send aLookup { home. token. oids } to the authority on my channel to it, if one is open (TesseraAuthorityWire lookUpRequest:); it is kept for the next one until it is answered."
	self toAuthority: (TesseraAuthorityWire lookUpRequest: aLookup)
]

{ #category : #staging }
TesseraNodeLoop >> lookedUp: anAnswer [
	"The authority's answer to a lookup, { #lookedUp. home. token. pairs } (TesseraAuthorityWire answerFrom:; TM5's slice 5i2): the lookup it answers leaves lookups, and the answer goes to the replica of the home it names as a TesseraLookupAnswer, with what the channel it came on says of the machine at its other end: 'received on a secure channel from a machine in the role of identity authority, and from no other' (§1.2 rule 5, 'The lookup'; TesseraHome isLookupAnswer:). An answer that matches no lookup I keep — one asked again on a new channel and answered twice — goes to the home all the same, which discards what it no longer awaits."
	| kept |
	kept := self lookups detect: [ :each | each first = (anAnswer at: 2) and: [ (each at: 2) = (anAnswer at: 3) ] ] ifNone: [ nil ].
	kept ifNotNil: [ :each | self lookups remove: each ].
	self
		tellHome: (anAnswer at: 2)
		selector: #worldLookedUp:token:
		arguments: { TesseraLookupAnswer answers: (anAnswer at: 4) peer: authority link channel peer. anAnswer at: 3 }
]

{ #category : #staging }
TesseraNodeLoop >> lookups [
	"The lookups sent to the authority and not yet answered, { home. token. oids } each (lookUp:)."
	lookups ifNil: [ lookups := OrderedCollection new ].
	^ lookups
]

{ #category : #staging }
TesseraNodeLoop >> groupOf: aHome [
	"The number of my group for a home I run a replica of — every home of a node's deployment is in its one group in Phase 0's run (T52) —, nil for any other home."
	^ (homes anySatisfy: [ :each | each first notNil and: [ each first = aHome ] ])
		ifTrue: [ groupNumber ]
		ifFalse: [ nil ]
]

{ #category : #staging }
TesseraNodeLoop >> sendLookups [
	"Send every lookup not yet answered on my connection to the authority (sendLookup:): on a new connection, and once the authority grants again after refusing (TM5's slice 5i2)."
	self lookups asArray do: [ :each | self sendLookup: each ]
]

{ #category : #staging }
TesseraNodeLoop >> firstRanges: someRecords [
	"Before I start (TESSERA v1.6, slice 5m): the records { home. low. high } of the first reservations of OIDs of my deployment's homes, the serials low to high of each home's OIDs, from the deployment's facts (TesseraNodeMain), which rangeOf: answers from."
	ranges := (someRecords collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #staging }
TesseraNodeLoop >> rangeOf: anOid [
	"The record { home. low. high } of the first reservation my owner gave me (firstRanges:) that holds anOid, or nil: what a replica routes a declared OID by before it looks it up (§1.1.2; §1.2 rule 5, L453; TESSERA v1.6, slice 5m). The port reserves a home's OIDs under its key (ADR-T01 B.4)."
	| home serial |
	ranges isNil ifTrue: [ ^ nil ].
	home := TesseraOids homeOf: anOid.
	serial := TesseraOids serialOf: anOid.
	^ ranges detect: [ :each | each first = home and: [ serial between: (each at: 2) and: (each at: 3) ] ] ifNone: [ nil ]
]

{ #category : #lease }
TesseraNodeLoop >> askCertification: aRequest [
	"A home's request for the runs of sessions closed at the identity authority, { home. low. limit. token } (TesseraHome askForCertificationIfDue; TM6's slice 6c), sent on my channel to the authority as record 4 with the home and token, which its answer names again (authorityAnswered: sends it to that home's replica). Without an open channel the request is lost: the home asks again at its next interval, as for a range (askRange:)."
	self toAuthority: (TesseraAuthorityWire runsRequest: (aRequest at: 2) limit: (aRequest at: 3) home: aRequest first token: (aRequest at: 4))
]

{ #category : #journal }
TesseraNodeLoop >> wantDispatch: aRequest [
	"A home's call { home. target. operation. arguments. token. attempt } to the non-production journal's process, on the link to the role that it calls (TesseraJournalLink want:for:); answered #(#unavailable) at once where I was given no journal."
	journalLinks isEmpty ifTrue: [ ^ self dispatched: aRequest first token: (aRequest at: 5) answer: #(#unavailable) ].
	((aRequest at: 2) = #recipient ifTrue: [ journalLinks last ] ifFalse: [ journalLinks first ]) want: aRequest for: self
]

{ #category : #dispatch }
TesseraNodeLoop >> dispatched: aHome token: aToken answer: anAnswer [
	"Give my replica of aHome the answer to its call under aToken, as a simulated world gives it (TesseraHome worldDispatched:, which ends the home's leadership where the report it commits finds it lost); whether it was sent (a full mailbox refuses it)."
	^ self tellHome: aHome selector: #worldDispatched: arguments: { { aToken. anAnswer } asReadOnlyCopy }
]

{ #category : #journal }
TesseraNodeLoop >> readJournal [
	"The answers the journal's process sent since the last pass, each to the home it names (TesseraJournalLink readFor:)."
	journalLinks do: [ :each | each readFor: self ]
]

{ #category : #'instance creation' }
TesseraNodeLoop class >> newRandom [
	"The generator one loop draws its election timeouts from, seeded with 64 bits of the operating system's entropy (Random new). The voters of a group must draw apart: two that draw the same timeouts campaign at the same instants, each votes for itself, and once their leader is gone neither is ever elected. Until 2026-12-22 the seed was the node's id plus the wall clock's milliseconds, which is one number for two nodes whose starts lie as far apart as their ids."
	| source |
	source := Random new.
	^ TesseraSeededRandom seed: (source nextWord bitShift: 32) + source nextWord
]

{ #category : #lease }
TesseraNodeLoop >> authorityAnswered: anAnswer [
	"One answer of the authority: a grant the holder takes makes the voter validate what it holds durably (revalidate) and my next request is asked for at once; a grant it does not take (an old one, or one that fails verification) is ignored; a further range of a home's reservations goes to the replica of the home the answer names (rangeGranted:; TM4's slice 4f5; TM5's slice 5i1); the runs closed at the authority go to the replica of the home the answer names, with the token of its request, as a simulated world gives them (worldCertified:, which ends the home's leadership where the commit of a closure finds it lost; TM6's slices 6c and 6k2); a lookup's answer goes to the home it names (lookedUp:; TM5's slice 5i2); a refusal is noted, and the holder asks under a new ID where it was its request (refused:). A grant the holder takes shows the authority answering again, so the lookups it refused while it could not are sent again (sendLookups)."
	| kind |
	kind := anAnswer first.
	kind = #grant ifTrue: [
		(holder take: (anAnswer at: 3)) ifTrue: [
			self guarded: [ raft revalidate ] otherwise: false.
			leaseDueAt := 0.
			self note: { #leased. holder remaining // 1000 }.
			self sendLookups ] ].
	kind = #range ifTrue: [
		self
			tellHome: (anAnswer size > 4 ifTrue: [ anAnswer at: 5 ] ifFalse: [ nil ])
			selector: #rangeGranted:
			arguments: { { anAnswer at: 2. anAnswer at: 3. anAnswer at: 4 } asReadOnlyCopy } ].
	(kind = #runs and: [ anAnswer size = 5 ]) ifTrue: [
		self
			tellHome: (anAnswer at: 4)
			selector: #worldCertified:
			arguments: { { anAnswer at: 5. anAnswer at: 2. anAnswer at: 3 } asReadOnlyCopy } ].
	kind = #lookedUp ifTrue: [ self lookedUp: anAnswer ].
	kind = #step ifTrue: [
		(registering notNil and: [ anAnswer last = registering first ]) ifTrue: [ self registeredWith: #registered ].
		(anAnswer at: 2) == #show ifTrue: [ self fencesStated: anAnswer last ].
		((anAnswer at: 2) == #orders and: [ anAnswer last notNil ]) ifTrue: [ self tellHome: anAnswer last first selector: #worldOrdered: arguments: { anAnswer last last } ] ].
	kind = #refused ifTrue: [
		(registering notNil and: [ (anAnswer at: 2) isNil or: [ (anAnswer at: 2) = (TesseraAuthorityWire nameOfStep: #register) ] ]) ifTrue: [ self registeredWith: (anAnswer at: 3) ].
		self note: { ((anAnswer at: 3) beginsWith: TesseraAuthority otherStorage) ifTrue: [ #otherStorage ] ifFalse: [ #authorityRefused ]. anAnswer at: 3 }.
		holder isNil ifFalse: [ holder refused: (anAnswer at: 2) ] ]
]

{ #category : #accessing }
TesseraNodeLoop >> connections [
	"The connections of my machine, for which run: rests between passes."
	^ connections
]

{ #category : #initialization }
TesseraNodeLoop >> connections: someConnections machines: someMachineIds group: aGroupNumber [
	"Before I listen (TM7's slice 7d): the connections of my machine (TesseraConnections), certified as a replica of group aGroupNumber, and the machine identity of every voter of the group, by node id."
	connections := someConnections.
	machines := someMachineIds asArray.
	groupNumber := aGroupNumber.
	connections reporter: [ :link :text | self note: { #ended. link peerMachine. text } ]
]

{ #category : #lease }
TesseraNodeLoop >> lease: aHolder authority: aMachineId port: aPort [
	"Before I start, after I was given my connections (TM4's slice 4f4): aHolder, my voter's lease holder, becomes its fence, reading the clock that counts through sleep afresh whenever it is asked (H13, L2723); its requests go to the identity authority on the machine aMachineId, listening on the loopback port aPort, on a channel that I keep (TesseraKeptLink): as soon as one is open my next request is asked for, and every lookup not yet answered is sent (sendLookups; TM5's slice 5i2). A port not granted (T32), and a credential of mine that no longer stands, are noted."
	holder := aHolder.
	holder timer: [ SystemClock continuousMicros ].
	raft fence: holder.
	leaseDueAt := 0.
	authority := TesseraKeptLink
		to: aMachineId
		port: aPort
		role: self role
		peerRole: TesseraTrustRecords identityAuthority
		over: connections.
	authority reporter: [ :why | self note: { #refused. #authority. why } ].
	authority whenOpen: [ :link |
		leaseDueAt := 0.
		self sendLookups ]
]

{ #category : #connections }
TesseraNodeLoop >> peerOf: aLink [
	"The voter at the other end of an open link that a peer made, by its machine, which the channel proved."
	| machine |
	machine := aLink channel peer machineId.
	^ peers detect: [ :each | (machines at: each) = machine ]
]

{ #category : #connections }
TesseraNodeLoop >> keeper: aKeeper [
	"Before I start (TM7's slice 7f): what keeps my machine's credential current (TesseraCredentialKeeper), over the connections that I step; I step it in each pass. Without one my machine's credential lapses. The key pair that a rotation replaced is destroyed once the Task that serves the callers has let go of it (sharing:; slice 7h)."
	keeper := aKeeper.
	keeper destroyWhen: [ sharing isNil or: [ sharing isTaken ] ]
]

{ #category : #connections }
TesseraNodeLoop >> role [
	"The role in which I speak to my peers and to the authority."
	^ TesseraTrustRecords replicaOfGroup: groupNumber
]

{ #category : #connections }
TesseraNodeLoop >> voterConnected: aLink [
	"A voter opened a channel to me: any older one of the same voter is closed, since a machine that lost its power never ended it, and it would keep its place for ever."
	| machine |
	machine := aLink channel peer machineId.
	connections accepted do: [ :each |
		(each ~~ aLink and: [ each channel peer machineId = machine ]) ifTrue: [ connections end: each with: 'a newer channel of the same voter' ] ]
]

{ #category : #staging }
TesseraNodeLoop >> supplier [
	"Under what my replicas' answers to a stager are signed: { my machine's signed credential. my group's number. the suite. the name of its private key }, as my machine holds them now."
	| trust |
	trust := connections trust.
	^ { trust credential signed. groupNumber. trust suite. trust keyName } asReadOnlyCopy
]

{ #category : #journal }
TesseraNodeLoop >> journal: aMachineId port: aPort [
	"Before I start, after I was given my connections (TM6's slice 6k2): the non-production journal's process on the machine aMachineId listens at the place aPort (TesseraConnections); my homes' calls to the test journal and to the test recipient go to it, each over a channel to its role (TesseraJournalLink)."
	journalLinks := { TesseraTrustRecords journal. TesseraTrustRecords recipient } collect: [ :each |
		TesseraJournalLink to: aMachineId port: aPort role: self role peerRole: each over: connections ]
]

{ #category : #trust }
TesseraNodeLoop >> sharing: aSharedTrust [
	"Before I start (TM7's slice 7g): what my machine's trust learns goes on to the Task that serves the callers (TesseraSharedTrust), and a floor that a caller brought there comes to my trust; I step it in each pass."
	sharing := aSharedTrust
]

{ #category : #initialization }
TesseraNodeLoop >> telling: aBlock [
	"Before I start: aBlock is given each event as it happens, as status keeps it: { milliseconds since I was made. its name } and what belongs to it. For a run that reports when each was (TM7's slice 7z)."
	teller := aBlock
]

{ #category : #trust }
TesseraNodeLoop >> tellTrust [
	"Where my machine's trust holds another floor, or other credentials of the identity authority, than I last told: tell my voter's lease holder, which asks for a lease at once where it lost the one it held (§6.4.3, 'A lease whose signer is refused'), and every replica (TesseraHome trustIs:). A floor that refuses every credential of the authority that my machine knows is told like any other: a lease ends with its signer whether or not its successor is known. It goes to a replica before anything else that I have for it: one whose mailbox refuses it gets nothing from me until it took it (tell:selector:arguments:)."
	| trust floor authorities news waiting |
	trust := connections trust.
	floor := trust floor.
	authorities := trust authorities.
	(toldTrust notNil and: [ (toldTrust at: 1) == floor and: [ (toldTrust at: 2) == authorities ] ]) ifFalse: [
		toldTrust := { floor. authorities. { floor signed. (authorities collect: [ :each | each signed ]) asArray asReadOnlyCopy } asReadOnlyCopy }.
		untold := (homes collect: [ :each | each last ]) asArray.
		holder isNil ifFalse: [
			(holder floor: (toldTrust at: 3) first credentials: ((toldTrust at: 3) at: 2)) ifFalse: [
				leaseDueAt := 0.
				self note: #(#leaseRefused) ] ].
		self note: { #trust. floor sequence. floor epoch } ].
	untold isEmpty ifTrue: [ ^ self ].
	news := toldTrust at: 3.
	waiting := untold.
	untold := #().
	untold := (waiting reject: [ :each | self tell: each selector: #trustIs: arguments: { news } ]) asArray
]

{ #category : #lease }
TesseraNodeLoop >> toAuthority: aRequest [
	"Send the bytes on my channel to the identity authority; they are lost where I have none open, or a crowded one. Answers whether they went."
	^ authority notNil and: [ authority write: aRequest ]
]
