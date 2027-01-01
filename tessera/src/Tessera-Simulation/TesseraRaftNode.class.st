"I am one voter of a simulated replica group, Raft as TESSERA §2.1 requires it (standard Raft per group, crash and recovery failures; the TESSERA session's TM2 world design), a plain object that the world owns and steps: every message takes the simulated time, the run's seeded generator and a collection of actions, and appends to it what the world must do — { #send. peer. message } (messages are Arrays: #requestVote, #vote, #append, #appended, #snapshot, #preVote, #preVoted, #restoring, #restoreThrough), { #timer. time }, { #leader. term } when I become leader, { #follower. term } when I leave leadership, { #committed. index } when my commit index advances, { #installed. cut } when my store takes a leader's checkpoints, { #stopped } when my store stops me. My term and vote live in my store (TesseraMemoryStore, or TesseraFileStore on a node), written before I answer anything that depends on them; my log is my store's entries, each kept with the term of the leader I accepted it from. I grant a vote once per term, to a candidate whose log is at least as up to date as mine (and never in a term whose vote my store could not verify, #abstain); a follower takes a leader's entries after the consistency check and truncates a conflicting suffix; a leader commits an entry of its own term once a majority holds it, and the entries before it with it, never an earlier term's by counting alone (§7.8's fault, L2997). Every answer to an append carries the checkpoints my store holds, verified as they are read (heldCopies: { home. cut. C } for each home of my group whose copy verifies, none when it holds none; TM4's slice 4b, a copy per home since TM5's slice 5a1), and as leader I keep each peer's (copies), so that a home can tell which voters hold a verified copy of its cut (holders, a pair { node. copy } for each copy held) without a message of its own; a new leader learns them with its first round of appends. My store's log may begin after a base, a prefix compacted through a cut that every home's qualifying checkpoint covers (TM4's slice 4b2): the consistency check reads the base's term (termAt:), an index below the base passes it and entries at or below it are skipped, my commit index starts at the base, and a peer whose next index lies below my base gets my store's checkpoints instead of entries, a copy for each home of my group, through the least of their cuts (sendSnapshotTo:into:, Raft's InstallSnapshot), which it installs together (install:from:at:random:into:) and answers as an append through the cut. A store that stops me (a checksum failure, §2.1) leaves me silent until it is rebuilt. As leader I append an entry only within what my store's quota leaves for it (§2.4; Appendix A), which the storage account I keep decides (TesseraStorageAccount, storageAccount; TM6's slice 6i2): a normal entry within its home's quota and within the normal high-water mark of my group's homes together, a reclamation control or a readiness entry within its own class's share, none spending another's; what is left of the quota is for my checkpoint copies (recovery and checkpoint staging). An entry there is no room for is refused before effect: TesseraLogExhausted, nothing appended. timing is { electionMin. electionMax. heartbeat. batch }, in simulated ticks: the port's values, which its profile states (Appendix A gives none).

Under fencing mechanism 3 (§6.4.3; TM4's slice 4f2) my owner gives me a fence (fence:), the lease holder of my incarnation (TesseraLeaseHolder; nil keeps TM2's plain Raft, for the Raft tests alone). Without a live lease I write nothing durably and report nothing: an append, a vote request or a snapshot is left unanswered, a message of a later term is ignored, a follower or candidate does not campaign, a proposal answers nil, and a leader pauses (isPaused): it sends nothing and hears nothing, as one that is cut off for a moment, and goes on in its term once it has a lease again. Where that takes the shortest election timeout it steps down in memory, so that a leased voter can be elected (leadership stays Raft's, L1713; 4f's Q3); the others, which hear no heartbeat meanwhile, stand for election no later than if it had stepped down at once. So a floor that refuses the leases of a whole lineage costs one round of lease requests and no election (§6.4.3, 'A lease whose signer is refused'; TM7's slice 7z). With one, I validate the fence after every durable write and before every report (validate): what is durable then becomes eligible — my log through its last entry, by index and term, and my term and vote — and my store records it, after the validation and never before (recordEligibility:committed:by:, L1697), with how far I know my log to be committed, for a restoration to read (recordCommitWith:; TM9's slice 9a1). A report never names more than is eligible (L1695): an append's acknowledgment and its refusal's hint are capped at my eligible index, a vote is granted only when the eligible vote is that grant, also a repeated grant found on my disk, and as leader I count my own entries toward a quorum only through my eligible index. After a restart I start from my store's record of eligibility, nothing beyond it eligible until I validate again (L1696). Bytes written while my lease had lapsed become eligible when a later live lease validates them after they were durable (T42; 4f's Q2).

The simulated group under leases (TM4's slice 4f3): I tell my fence of every validation with what it made eligible (the fence's validated:, { logIndex. logTerm. term. vote }), so that a world's oracle can check when each happened. A world may defer my validation (deferValidation:, its fault #stallValidation; 4f's Q10): validate then answers false and makes nothing eligible, so that what I write meanwhile is reported no further than what was eligible before — a write not acknowledged, a vote not granted, a leader's own entry not counted (L2710–L2712) — until my owner lets me validate again (deferValidation: false, revalidate). A truncation lowers what is eligible in memory as my store lowers its record (lowerEligibleTo:), so that an index whose entry has changed is never named before it is validated again. Every durable write of mine marks me unvalidated (from my boot, and at each append, truncation, term or vote written, snapshot installed), and a validation that finds nothing written since the last one makes the same eligible again without reading my store, whose reads verify checksums: a heartbeat costs no read, save the one in which I record the last commit (recordCommitAtRest).

A world may also hold my eligibility from one entry on (holdEligibilityFrom:, its hold #eligibility armed for a proposal; §7.3 L2537, TM6's slice 6n): while the hold stands, a validation makes my log eligible no further than the entry before the held index (heldFrom), and my term and vote eligible as ever, so that I vote, campaign and lead while no report of mine names the held entry or any after it — an entry of mine durable, and not eligible, as a stalled storage write leaves one. What was eligible before the hold stays eligible. My owner lifts the hold with nil and lets me validate again (revalidate).

The group's outbox account (TM6's slice 6i; §2.4 L1031 to L1033): as leader memory, as the storage account is, I keep a TesseraOutboxAccount (outboxAccount) of what each home's replica on me has applied of outbox items and of the charge each home reserved for an effectful transition before proposing it; the replicas report to me and reserve through their ports. Its reservations are cleared as I become leader (becomeLeader:into:), so that none of an earlier term stands; the reports stand, since they are of applied state. The storage account counts what each home's outbox takes from it.

A path between two voters may carry one way and lose the other (TM7's slice 7m; the elections of standard Raft, which §2.1 asks for). A leader that has sent quorumRounds heartbeats without an answer from a majority steps down in memory, in its term: it can commit nothing, and its heartbeats would keep the others from an election. quorumRounds is timing's fifth element, or else as many rounds as the longest election timeout has; I count rounds and not time, so that a process that stood still for a while judges by what it sent since. A voter that hears a leader, and a leader that hears a majority, leave a request for a vote unread, whatever its term (hearsLeaderAt:): a voter that hears nobody would otherwise end the others' terms again and again.

Such a voter does not raise its own term either (TM7's slice 7p; the vote before the vote, Ongaro's dissertation, §9.6): when its election deadline passes it asks the others whether they would vote for it in the next term (askAt:random:into:, #preVote), and campaigns once a majority would. Its term thus stays the group's while it is cut off, or while a message that takes longer than an election timeout is on its way to it; before, it refused with a later term what the leader sent it next, and the leader stepped down on reading that. The answer (support:from:into:, #preVoted) promises nothing and nothing is written for it.

A checkpoint may take longer to arrive than many heartbeats, so one copy at a time is on its way to a peer (sendSnapshotTo:into:, underWay): until the peer has acknowledged it, a heartbeat to it carries nothing that it could refuse (beat:into:). It goes again where the peer has not acknowledged it for as many heartbeats as the longest election timeout has, then twice as many, up to eight times. An owner whose channels lose nothing without its knowledge tells me of each loss (isToldOfLosses:, checkpointLostTo:): then it goes again with the next heartbeat, and by the clock after eight times as long, for a peer whose store refused it. To such an owner's peers I send each entry once, too, and a heartbeat then names the last entry sent (beat:into:, mend:after:into:).

A voter that was rebuilt (§2.1, L904; the store's isRestoring) keeps its term and its vote, and lacks entries that it once acknowledged: a leader counted them, and answered a caller on the strength of them. Voting for a candidate that lacks one would lose it, and so would standing for election itself. So until it holds again what it had, it votes for nobody, says yes to no question and does not campaign; it follows, takes entries and acknowledges what it holds. What it had it does not know, but it is all in its leader's log as that log stood at any moment after the rebuild: an entry it acknowledged under this leader was appended before, and one of an earlier term that was committed is in the log of every leader elected without its vote since. So it asks (#restoring, naming the epoch that its rebuild counted) and the leader answers with its last index (#restoreThrough, naming that epoch, which no message sent before the rebuild can); once an append shows that it holds the leader's log so far, in the same term, it votes again (restored:from:into:). A leader that hears the question counts nothing any more of what the peer acknowledged before."
Class {
	#name : #TesseraRaftNode,
	#superclass : #IdentityObject,
	#instVars : [ 'id', 'peers', 'group', 'store', 'incarnation', 'timing', 'role', 'commitIndex', 'votes', 'nextIndex', 'matchIndex', 'deadline', 'heartbeatDue', 'leader', 'stopped', 'copies', 'storage', 'fence', 'eligible', 'eligibleVote', 'deferred', 'unvalidated', 'outbox', 'heldFrom', 'unanswered', 'heardAt', 'pausedAt', 'supporters', 'underWay', 'told', 'mending', 'restoreThrough', 'restored', 'recordedCommit', 'quietRounds' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraRaftNode class >> id: anId peers: someIds group: aGroup store: aStore incarnation: anIncarnation timing: anArray [
	^ self new setId: anId peers: someIds group: aGroup store: aStore incarnation: anIncarnation timing: anArray
]

{ #category : #replication }
TesseraRaftNode >> accept: aMessage from: aSender at: aTime random: aRandom into: someActions [
	"AppendEntries: refused for an earlier term or a failed consistency check; otherwise a conflicting suffix truncated, the missing entries appended, each with the leader's term as the term I accepted it in (§6.4.3 'Across a restart'), the commit index raised to what the leader committed and I hold. An index below my log's base passes the check, and an entry at or below it is skipped: those entries were committed, and my checkpoints cover them (TM4's slice 4b2). Every answer carries my store's verified checkpoints (heldCopies), and last the index that the append followed, so that a leader knows which one a refusal answers. Under a fence I validate after my writes and before I answer, and the index an answer names — the match, or a refusal's hint — is never past my eligible index (L1695), also for entries a heartbeat finds already in my log; a truncation lowers what is eligible first (lowerEligibleTo:), so that a validation that fails after it names none of the new entries."
	| term prevIndex ok entries match |
	term := self term.
	(aMessage at: 2) < term ifTrue: [ ^ someActions add: { #send. aSender. { #appended. term. id. false. 0. self heldCopies. aMessage at: 4 } } ].
	self hear: (aMessage at: 3) at: aTime random: aRandom into: someActions.
	prevIndex := aMessage at: 4.
	ok := prevIndex < store base or: [ store lastIndex >= prevIndex and: [ (store termAt: prevIndex) = (aMessage at: 5) ] ].
	ok ifFalse: [
		self validate.
		someActions add: { #send. aSender. { #appended. term. id. false. (store lastIndex min: prevIndex - 1) min: self eligibleIndex. self heldCopies. prevIndex } }.
		^ self restored: nil from: aSender into: someActions ].
	entries := aMessage at: 6.
	entries do: [ :each |
		each index > store base ifTrue: [
			(store lastIndex >= each index and: [ (store termAt: each index) ~= each term ]) ifTrue: [
				store truncateFrom: each index by: incarnation.
				unvalidated := true.
				self lowerEligibleTo: each index - 1 ].
			store lastIndex < each index ifTrue: [
				store append: each acceptedIn: term by: incarnation.
				unvalidated := true ] ] ].
	match := prevIndex + entries size max: store base.
	self advanceCommitTo: ((aMessage at: 7) min: match) into: someActions.
	self validate.
	someActions add: { #send. aSender. { #appended. term. id. true. match min: (self eligibleIndex max: store base). self heldCopies. prevIndex } }.
	self restored: match from: aSender into: someActions
]

{ #category : #replication }
TesseraRaftNode >> acknowledge: aMessage from: aSender into: someActions [
	"A peer's answer to an append. One that lacks a whole batch or more still, a peer that was away, gets the next at once and not with the next heartbeat; one that lacks less has the rest under way, or gets it with the next round. Where each entry goes once (isToldOfLosses:), a peer that has all that I sent gets at once what I did not send yet; one that refuses has not got what I sent, and gets it from the entry after its own last one."
	| var before |
	(role = #leader and: [ (aMessage at: 2) = self term ]) ifFalse: [ ^ self ].
	unanswered at: aSender put: 0.
	aMessage size >= 6 ifTrue: [ copies at: aSender put: (aMessage at: 6) ].
	(aMessage at: 4)
		ifTrue: [
			before := matchIndex at: aSender.
			matchIndex at: aSender put: (before max: (aMessage at: 5)).
			nextIndex at: aSender put: (told ifTrue: [ (nextIndex at: aSender) max: (matchIndex at: aSender) + 1 ] ifFalse: [ (matchIndex at: aSender) + 1 ]).
			((underWay includesKey: aSender) and: [ (aMessage at: 5) >= (underWay at: aSender) first ]) ifTrue: [ self checkpointLostTo: aSender ].
			self advanceLeaderCommitInto: someActions.
			(matchIndex at: aSender) >= ((nextIndex at: aSender) - 1) ifTrue: [ mending removeKey: aSender ifAbsent: [ nil ] ].
			((matchIndex at: aSender) > before and: [ self isToSendMoreTo: aSender ]) ifTrue: [
				self sendAppendTo: aSender into: someActions ] ]
		ifFalse: [
			told ifTrue: [ ^ self mend: aSender after: aMessage into: someActions ].
			nextIndex at: aSender put: (((nextIndex at: aSender) - 1 min: (aMessage at: 5) + 1) max: 1).
			self sendAppendTo: aSender into: someActions ]
]

{ #category : #rebuilding }
TesseraRaftNode >> restored: anIndexOrNil from: aLeader into: someActions [
	"After each answer to my leader, while I restore my log after a rebuild: I hold aLeader's log through anIndexOrNil, or nil where it is not known yet. Once that reaches the end that the leader named after the rebuild, in its present term, my store says that I vote again; before it named one, I ask."
	store isRestoring ifFalse: [ ^ self ].
	(restoreThrough isNil or: [ restoreThrough first ~= self term ]) ifTrue: [
		restoreThrough := nil.
		^ someActions add: { #send. aLeader. { #restoring. self term. id. store epoch } } ].
	(anIndexOrNil notNil and: [ anIndexOrNil >= restoreThrough last ]) ifFalse: [ ^ self ].
	store endRestoring: incarnation.
	unvalidated := true.
	restoreThrough := nil.
	someActions add: { #restored. anIndexOrNil }
]

{ #category : #rebuilding }
TesseraRaftNode >> answerRestoring: aMessage from: aSender into: someActions [
	"As leader: where my log ends now, for a peer that was rebuilt and names the epoch of its rebuild. What it acknowledged before that is no longer on its disk, and what was on its way to it, a checkpoint perhaps, found another one there: so I count nothing of either, once for each epoch."
	(role = #leader and: [ (aMessage at: 2) = self term ]) ifFalse: [ ^ self ].
	(restored at: aSender ifAbsent: [ nil ]) = (aMessage at: 4) ifFalse: [
		restored at: aSender put: (aMessage at: 4).
		matchIndex at: aSender put: 0.
		mending removeKey: aSender ifAbsent: [ nil ].
		self checkpointLostTo: aSender ].
	someActions add: { #send. aSender. { #restoreThrough. self term. id. aMessage at: 4. store lastIndex } }
]

{ #category : #rebuilding }
TesseraRaftNode >> takeRestoreThrough: aMessage from: aSender [
	"My leader's answer: where its log ended after my rebuild. An answer to another epoch, of another term or of another voter than the leader I follow says nothing; the first one stands."
	(store isRestoring and: [ restoreThrough isNil and: [ (aMessage at: 2) = self term and: [ aSender = leader and: [ (aMessage at: 4) = store epoch ] ] ] ]) ifFalse: [ ^ self ].
	restoreThrough := { aMessage at: 2. aMessage at: 5 }
]

{ #category : #replication }
TesseraRaftNode >> mend: aPeer after: aRefusal into: someActions [
	"aPeer refused an append: it has not got the entries before it, though I sent them once (isToldOfLosses:), or has others in their place. It gets a batch from the entry after the last one that its answer names, and no more until it has acknowledged that. Its answer to the batch names where that begins, and a refusal then has me go back further; its answer to a heartbeat after the batch names where that ends, and a refusal says that the batch was lost. The appends that were on their way before the batch are refused too: such a refusal names neither, and asks for nothing more."
	| var next asked |
	next := nextIndex at: aPeer.
	asked := aRefusal at: 7.
	((mending includesKey: aPeer) and: [ asked ~= (next - 1) and: [ asked ~= (mending at: aPeer) ] ]) ifTrue: [ ^ self ].
	next := (next - 1 min: (aRefusal at: 5) + 1) max: 1.
	nextIndex at: aPeer put: next.
	matchIndex at: aPeer put: ((matchIndex at: aPeer) min: next - 1).
	mending removeKey: aPeer ifAbsent: [ nil ].
	self sendAppendTo: aPeer into: someActions.
	mending at: aPeer put: next - 1
]

{ #category : #replication }
TesseraRaftNode >> advanceCommitTo: anIndex into: someActions [
	anIndex > commitIndex ifTrue: [
		commitIndex := anIndex.
		someActions add: { #committed. anIndex } ]
]

{ #category : #replication }
TesseraRaftNode >> advanceLeaderCommitInto: someActions [
	"The highest index of my term that a majority holds as eligible is committed, and every entry before it; an earlier term's entry never by counting alone (§6.4.3 'To learn late of a quorum is not to form one'). My followers' matches are their eligible indexes, and I count myself only through mine. Nothing at or below my log's base is counted: it was committed."
	| own |
	own := self eligibleIndex.
	store lastIndex to: (commitIndex max: store base) + 1 by: -1 do: [ :n |
		((store entryAt: n) term = self term and: [ (peers count: [ :each | (matchIndex at: each) >= n ]) + (own >= n ifTrue: [ 1 ] ifFalse: [ 0 ]) >= self majority ])
			ifTrue: [ ^ self advanceCommitTo: n into: someActions ] ]
]

{ #category : #elections }
TesseraRaftNode >> becomeLeader: aTime into: someActions [
	"A majority voted for me. A question of mine that is still out, asked when the votes came late (askAt:random:into:), is dropped: a yes to it had me campaign as leader, and lead no more without a word."
	role := #leader.
	leader := id.
	supporters := nil.
	pausedAt := nil.
	copies := Dictionary new.
	underWay := Dictionary new.
	mending := Dictionary new.
	restored := Dictionary new.
	self outboxAccount clearReservations.
	peers do: [ :each |
		nextIndex at: each put: store lastIndex + 1.
		matchIndex at: each put: 0.
		unanswered at: each put: 0 ].
	someActions add: { #leader. self term }.
	self heartbeat: aTime into: someActions
]

{ #category : #elections }
TesseraRaftNode >> campaign: aTime random: aRandom into: someActions [
	"A majority would vote for me (countSupport:at:random:into:): begin an election in the next term, voting for myself (persisted first, then validated under a fence, so that my own vote counts only once it is eligible). Without a live lease I do not campaign: I wait for another deadline."
	| term |
	(self isUnleased or: [ store isRestoring ]) ifTrue: [ ^ self resetDeadline: aTime random: aRandom into: someActions ].
	term := self term + 1.
	self persistTerm: term vote: id.
	role := #candidate.
	votes := Set new.
	supporters := nil.
	leader := nil.
	self resetDeadline: aTime random: aRandom into: someActions.
	self validate ifFalse: [ ^ self ].
	votes add: id.
	peers do: [ :each | someActions add: { #send. each. { #requestVote. term. id. store lastIndex. store lastTerm } } ].
	votes size >= self majority ifTrue: [ self becomeLeader: aTime into: someActions ]
]

{ #category : #accessing }
TesseraRaftNode >> commitIndex [
	^ commitIndex
]

{ #category : #reading }
TesseraRaftNode >> committedEntriesFrom: anIndex [
	"The committed entries from anIndex, each verified as it is read; from at or below my store's base they are gone (TesseraLogCompacted), and what they did is in its checkpoint."
	^ ((anIndex to: commitIndex) collect: [ :i | store entryAt: i ]) asArray
]

{ #category : #elections }
TesseraRaftNode >> count: aMessage at: aTime into: someActions [
	(role = #candidate and: [ (aMessage at: 2) = self term and: [ aMessage at: 4 ] ]) ifFalse: [ ^ self ].
	votes add: (aMessage at: 3).
	votes size >= self majority ifTrue: [ self becomeLeader: aTime into: someActions ]
]

{ #category : #running }
TesseraRaftNode >> crash [
	"The process ends: the store keeps what it acknowledged, the rest is gone."
	store detach: incarnation.
	role := #crashed
]

{ #category : #elections }
TesseraRaftNode >> grant: aMessage from: aSender at: aTime random: aRandom into: someActions [
	"RequestVote: a vote once per term, for a candidate whose log is at least as up to date as mine. None while I restore my log after a rebuild. Under a fence the vote is validated after it is durable, and granted in my answer only when the eligible vote is this one — also a repeated grant found on my disk (§6.4.3, L1695)."
	| term vote granted |
	term := self term.
	vote := self votedFor.
	granted := ((aMessage at: 2) = term and: [ store isRestoring not ]) and: [ (vote isNil or: [ vote = (aMessage at: 3) ]) and: [ self isUpToDate: aMessage ] ].
	granted ifTrue: [
		supporters := nil.
		self persistTerm: term vote: (aMessage at: 3).
		self resetDeadline: aTime random: aRandom into: someActions ].
	self validate.
	someActions add: { #send. aSender. { #vote. term. id. granted and: [ self holdsEligibleVote: { term. aMessage at: 3 } ] } }
]

{ #category : #replication }
TesseraRaftNode >> heartbeat: aTime into: someActions [
	peers do: [ :each |
		unanswered at: each put: (unanswered at: each) + 1.
		self beat: each into: someActions ].
	(fence notNil and: [ unvalidated not and: [ deferred not and: [ fence isLive ] ] ]) ifTrue: [ self recordCommitAtRest ].
	heartbeatDue := aTime + (timing at: 3).
	someActions add: { #timer. heartbeatDue }
]

{ #category : #accessing }
TesseraRaftNode >> id [
	^ id
]

{ #category : #accessing }
TesseraRaftNode >> isLeader [
	^ role = #leader
]

{ #category : #accessing }
TesseraRaftNode >> isStopped [
	^ stopped
]

{ #category : #accessing }
TesseraRaftNode >> leader [
	"The leader this node last heard of in its term, or nil."
	^ leader
]

{ #category : #accessing }
TesseraRaftNode >> majority [
	^ peers size + 1 // 2 + 1
]

{ #category : #private }
TesseraRaftNode >> persistTerm: aTerm vote: aVote [
	store setTerm: aTerm vote: aVote by: incarnation.
	unvalidated := true
]

{ #category : #proposing }
TesseraRaftNode >> propose: aType home: aHome payload: someBytes into: someActions [
	"As leader, append an entry of my term and send it; answer { index. term }, or nil when I am not leader, or hold no live lease under a fence (§6.4.3: I write nothing then). An entry my store's quota has no room for — its home's, its group's normal high-water mark, or its storage class's share — is refused before effect (TesseraStorageAccount admits:home:size:, §2.4): TesseraLogExhausted, nothing appended. Under a fence the entry is validated after it is durable, and I count it toward a quorum only once it is eligible (advanceLeaderCommitInto:)."
	| index entry |
	role = #leader ifFalse: [ ^ nil ].
	self isUnleased ifTrue: [ ^ nil ].
	(self storageAccount admits: aType home: aHome size: someBytes size) ifFalse: [ ^ TesseraLogExhausted new signal: (TesseraProfile storageClassOf: aType) ].
	index := store lastIndex + 1.
	entry := TesseraLogEntry group: group term: self term index: index home: aHome type: aType payload: someBytes.
	store append: entry by: incarnation.
	unvalidated := true.
	self validate.
	peers do: [ :each | self sendAppendTo: each into: someActions ].
	peers isEmpty ifTrue: [ self advanceLeaderCommitInto: someActions ].
	^ { index. entry term }
]

{ #category : #messages }
TesseraRaftNode >> receive: aMessage from: aSender at: aTime random: aRandom into: someActions [
	"A message of another voter. A request for a vote, or whether I would give one, is left unread while I hear a leader (hearsLeaderAt:); the second names a term that nobody is in yet. Any other message of a later term makes me a follower of that term first. Without a live lease (isUnleased) I hear nothing: most of what comes would have me write or report (§6.4.3), and a leader counts the answers it missed again with its next heartbeat."
	(stopped or: [ role = #crashed ]) ifTrue: [ ^ self ].
	[ self isUnleased ifTrue: [ ^ self ].
	((aMessage first = #requestVote or: [ aMessage first = #preVote ]) and: [ self hearsLeaderAt: aTime ]) ifTrue: [ ^ self ].
	aMessage first = #preVote ifTrue: [ ^ self support: aMessage from: aSender into: someActions ].
	(aMessage at: 2) > self term ifTrue: [ self stepDownTo: (aMessage at: 2) into: someActions ].
	aMessage first = #requestVote ifTrue: [ ^ self grant: aMessage from: aSender at: aTime random: aRandom into: someActions ].
	aMessage first = #vote ifTrue: [ ^ self count: aMessage at: aTime into: someActions ].
	aMessage first = #preVoted ifTrue: [ ^ self countSupport: aMessage at: aTime random: aRandom into: someActions ].
	aMessage first = #append ifTrue: [ ^ self accept: aMessage from: aSender at: aTime random: aRandom into: someActions ].
	aMessage first = #appended ifTrue: [ ^ self acknowledge: aMessage from: aSender into: someActions ].
	aMessage first = #snapshot ifTrue: [ ^ self install: aMessage from: aSender at: aTime random: aRandom into: someActions ].
	aMessage first = #restoring ifTrue: [ ^ self answerRestoring: aMessage from: aSender into: someActions ].
	aMessage first = #restoreThrough ifTrue: [ ^ self takeRestoreThrough: aMessage from: aSender ] ]
		on: TesseraLogFault do: [ :e | e return: (self stopInto: someActions) ]
]

{ #category : #private }
TesseraRaftNode >> resetDeadline: aTime random: aRandom into: someActions [
	| span |
	span := (timing at: 2) - (timing at: 1) + 1.
	deadline := aTime + (timing at: 1) + (aRandom nextBelow: span).
	someActions add: { #timer. deadline }
]

{ #category : #accessing }
TesseraRaftNode >> role [
	^ role
]

{ #category : #replication }
TesseraRaftNode >> sendAppendTo: aPeer into: someActions [
	"Send aPeer the entries from its next index, after the consistency check's index and its term; when that index lies below my log's base, the entries it needs are gone, and it gets my checkpoint instead (sendSnapshotTo:into:). Where each entry goes once (isToldOfLosses:), the next index is then the one after them, before aPeer has answered; else they go again until it has. While aPeer is given anew what it had not got (mend:after:into:), only what it acknowledges brings it more."
	| next prevIndex last |
	next := nextIndex at: aPeer.
	prevIndex := next - 1.
	prevIndex < store base ifTrue: [ ^ self sendSnapshotTo: aPeer into: someActions ].
	((mending includesKey: aPeer) and: [ prevIndex > (matchIndex at: aPeer) ]) ifTrue: [ ^ self ].
	last := store lastIndex min: next + (timing at: 4) - 1.
	told ifTrue: [ nextIndex at: aPeer put: last + 1 ].
	someActions add: { #send. aPeer. { #append. self term. id. prevIndex. store termAt: prevIndex. ((next to: last) collect: [ :i | store entryAt: i ]) asArray. commitIndex } }
]

{ #category : #initialization }
TesseraRaftNode >> setId: anId peers: someIds group: aGroup store: aStore incarnation: anIncarnation timing: anArray [
	"A voter over aStore; its commit index starts at the store's base, since a compacted prefix was committed (TM4's slice 4b2). Without a fence (fence:) it is TM2's plain Raft."
	id := anId.
	peers := someIds asArray.
	group := aGroup.
	store := aStore.
	incarnation := anIncarnation.
	timing := anArray.
	role := #follower.
	commitIndex := aStore base.
	votes := Set new.
	nextIndex := Dictionary new.
	matchIndex := Dictionary new.
	deadline := 0.
	heartbeatDue := 0.
	leader := nil.
	stopped := false.
	copies := Dictionary new.
	unanswered := Dictionary new.
	supporters := nil.
	underWay := Dictionary new.
	told := false.
	mending := Dictionary new.
	restoreThrough := nil.
	restored := Dictionary new.
	heardAt := 0.
	pausedAt := nil.
	fence := nil.
	eligible := nil.
	eligibleVote := nil.
	deferred := false.
	unvalidated := true.
	quietRounds := 0.
	store attach: anIncarnation.
	recordedCommit := store base
]

{ #category : #running }
TesseraRaftNode >> start: aTime random: aRandom into: someActions [
	"A node that starts, or restarts over its store, as a follower with an election deadline."
	self resetDeadline: aTime random: aRandom into: someActions
]

{ #category : #elections }
TesseraRaftNode >> stepDownTo: aTerm into: someActions [
	"A later term: written, then validated under a fence (a change of term is a durable Raft write, §6.4.3)."
	| wasLeader |
	wasLeader := role = #leader.
	self persistTerm: aTerm vote: nil.
	self validate.
	role := #follower.
	votes := Set new.
	supporters := nil.
	leader := nil.
	wasLeader ifTrue: [ someActions add: { #follower. aTerm } ]
]

{ #category : #private }
TesseraRaftNode >> stopInto: someActions [
	stopped := true.
	role := #stopped.
	someActions add: { #stopped }.
	^ self
]

{ #category : #accessing }
TesseraRaftNode >> store [
	^ store
]

{ #category : #accessing }
TesseraRaftNode >> term [
	^ store termAndVote first
]

{ #category : #elections }
TesseraRaftNode >> isAnsweredWithin: aCount [
	"As leader: whether a majority, myself in it, has answered one of the last aCount heartbeats."
	^ (peers count: [ :each | (unanswered at: each) < aCount ]) + 1 >= self majority
]

{ #category : #elections }
TesseraRaftNode >> hearsLeaderAt: aTime [
	"Whether this voter hears a leader, so that no election is wanted: as a follower, one that it heard within the shortest election timeout; as leader itself, one whom a majority answers within that time."
	role = #leader ifTrue: [ ^ self isAnsweredWithin: self shortestRounds ].
	^ role = #follower and: [ leader notNil and: [ aTime - heardAt < (timing at: 1) ] ]
]

{ #category : #elections }
TesseraRaftNode >> quorumRounds [
	"How many heartbeats a leader sends without an answer from a majority before it steps down: timing's fifth element, or as many as the longest election timeout has."
	^ timing size > 4 ifTrue: [ timing at: 5 ] ifFalse: [ self longestRounds ]
]

{ #category : #elections }
TesseraRaftNode >> longestRounds [
	"How many heartbeats the longest election timeout has, the one that is under way with them."
	^ ((timing at: 2) // (timing at: 3) max: 1) + 1
]

{ #category : #elections }
TesseraRaftNode >> shortestRounds [
	"How many heartbeats the shortest election timeout has, the one that is under way with them."
	^ ((timing at: 1) // (timing at: 3) max: 1) + 1
]

{ #category : #running }
TesseraRaftNode >> timeout: aTime random: aRandom into: someActions [
	"A timer: a leader's heartbeat when due, a follower's or candidate's question whether it would be elected once its deadline passed; a timer that no longer applies does nothing. A leader without a live lease under a fence pauses instead (pauseAt:random:into:); one that no majority has answered for quorumRounds heartbeats steps down when its next is due (slice 7m)."
	(stopped or: [ role = #crashed ]) ifTrue: [ ^ self ].
	[ self isPaused ifTrue: [ ^ self pauseAt: aTime random: aRandom into: someActions ].
	pausedAt := nil.
	(role = #leader and: [ aTime >= heartbeatDue and: [ (self isAnsweredWithin: self quorumRounds) not ] ]) ifTrue: [ ^ self leaveAt: aTime random: aRandom into: someActions ].
	role = #leader
		ifTrue: [ aTime >= heartbeatDue ifTrue: [ self heartbeat: aTime into: someActions ] ]
		ifFalse: [ aTime >= deadline ifTrue: [ self askAt: aTime random: aRandom into: someActions ] ] ]
		on: TesseraLogFault do: [ :e | e return: (self stopInto: someActions) ]
]

{ #category : #elections }
TesseraRaftNode >> dueAt [
	"The time at which timeout:random:into: has something to do, or nil for never: a leader's next heartbeat, for one without a live lease its next look at the fence; otherwise the deadline of an election."
	(stopped or: [ role = #crashed ]) ifTrue: [ ^ nil ].
	^ role = #leader ifTrue: [ heartbeatDue ] ifFalse: [ deadline ]
]

{ #category : #elections }
TesseraRaftNode >> leaveAt: aTime random: aRandom into: someActions [
	"As leader: step down in memory, in my term, and wait for an election deadline."
	role := #follower.
	leader := nil.
	pausedAt := nil.
	someActions add: { #follower. self term }.
	self resetDeadline: aTime random: aRandom into: someActions
]

{ #category : #fencing }
TesseraRaftNode >> pauseAt: aTime random: aRandom into: someActions [
	"As leader without a live lease (§6.4.3): send nothing and look again with each heartbeat that would be due, so that the first one goes out once my lease holder took a grant. After the shortest election timeout I step down, for a leased voter to be elected: no follower that heard my last heartbeat stands before then in any case."
	pausedAt isNil ifTrue: [ pausedAt := aTime ].
	aTime - pausedAt >= (timing at: 1) ifTrue: [ ^ self leaveAt: aTime random: aRandom into: someActions ].
	aTime >= heartbeatDue ifTrue: [
		heartbeatDue := aTime + (timing at: 3).
		someActions add: { #timer. heartbeatDue } ]
]

{ #category : #fencing }
TesseraRaftNode >> isPaused [
	"Whether I lead and hold no live lease: whoever proposes waits then, until I have one again or step down (pauseAt:random:into:)."
	^ role = #leader and: [ self isUnleased ]
]

{ #category : #accessing }
TesseraRaftNode >> votedFor [
	^ store termAndVote last
]

{ #category : #checkpoints }
TesseraRaftNode >> holders [
	"{ node. copy } for every verified checkpoint that I hold and that each peer whose answer I hold as leader holds, each copy { home. cut. C }, and { node. nil } for a node among those that holds none: who holds which verified checkpoint, as far as I know (TM4's slice 4b). A node holds a copy for each home of its group (TM5's slice 5a1) and is named once for each, so that a home picks its own copies out of the list."
	| known |
	known := OrderedCollection new.
	self add: self heldCopies of: id to: known.
	peers do: [ :each | (copies includesKey: each) ifTrue: [ self add: (copies at: each) of: each to: known ] ].
	^ known asArray asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraRaftNode >> sendSnapshotTo: aPeer into: someActions [
	"Send aPeer the checkpoints my store holds, verified as they are read, in place of entries my log no longer holds (Raft's InstallSnapshot; TM4's slice 4b2, a copy per home since TM5's slice 5a1): { #snapshot. term. leader. cut. the cut's term. copies }, each copy { home. cut. C. content }. The cut is my store's snapshotCut, the least over my group's homes of a copy's cut or, for a home of which my store holds none, my base: at my base or after it always, and at or below every copy's cut, so that the peer's log keeps what each home still needs. Without a verified copy I send nothing, and my store has stopped me. Nor do I where a home has no copy that my store cannot show to be created since (startOf:): the peer would take it for a new one, and begin it empty. That is seen before a checkpoint is read, since I ask with every round. Nor do I while one is on its way to aPeer that it has not acknowledged (underWay): on a path that takes a while for it, each further copy would wait behind the last, and all else behind them."
	| copied held cut |
	(self hasCheckpointUnderWayTo: aPeer) ifTrue: [ ^ self ].
	copied := store checkpointHomes.
	(copied notEmpty and: [ store homes allSatisfy: [ :home | (copied includes: home) or: [ (store startOf: home) notNil ] ] ]) ifFalse: [ ^ self ].
	held := store snapshotCopies.
	cut := store snapshotCut.
	self noteCheckpoint: cut to: aPeer.
	someActions add: { #send. aPeer. { #snapshot. self term. id. cut. store termAt: cut. held } }
]

{ #category : #checkpoints }
TesseraRaftNode >> beat: aPeer into: someActions [
	"This round's message to aPeer: what it lacks (sendAppendTo:into:), or, while a checkpoint is on its way to it, an append of nothing after nothing, which it accepts whatever its log holds: so I am heard, and hear it, and its answer names no more than its own base. Once the rounds that the checkpoint may take have passed it goes again. While entries are on their way that go once (isToldOfLosses:), an append of nothing after the last of them: my channel keeps the order, so that a peer that refuses it has not got them, and is sent them again (mend:after:into:)."
	| way last |
	last := (nextIndex at: aPeer) - 1.
	(self hasCheckpointUnderWayTo: aPeer) ifFalse: [
		(told and: [ last > (matchIndex at: aPeer) and: [ last >= store base ] ]) ifFalse: [ ^ self sendAppendTo: aPeer into: someActions ].
		^ someActions add: { #send. aPeer. { #append. self term. id. last. store termAt: last. #(). commitIndex } } ].
	way := underWay at: aPeer.
	(way at: 2) > 1 ifFalse: [
		underWay at: aPeer put: { way first. 0. way last }.
		^ self sendAppendTo: aPeer into: someActions ].
	underWay at: aPeer put: { way first. (way at: 2) - 1. way last }.
	someActions add: { #send. aPeer. { #append. self term. id. 0. 0. #(). 0 } }
]

{ #category : #checkpoints }
TesseraRaftNode >> checkpointLostTo: aPeer [
	"What was on its way to aPeer is no longer: aPeer has it, or my owner knows that it did not arrive, since the channel to it was full or ended. It goes with my next round where the peer needs it."
	underWay removeKey: aPeer ifAbsent: [ nil ]
]

{ #category : #replication }
TesseraRaftNode >> isToSendMoreTo: aPeer [
	"Whether aPeer, which has just acknowledged entries, gets the next at once: where it lacks a whole batch; or, where each entry goes once, where none is on its way to it and I hold one that it lacks."
	told ifTrue: [ ^ (nextIndex at: aPeer) - 1 <= (matchIndex at: aPeer) and: [ store lastIndex > (matchIndex at: aPeer) ] ].
	^ store lastIndex - (matchIndex at: aPeer) >= (timing at: 4)
]

{ #category : #checkpoints }
TesseraRaftNode >> hasCheckpointUnderWayTo: aPeer [
	^ (underWay includesKey: aPeer) and: [ ((underWay at: aPeer) at: 2) > 0 ]
]

{ #category : #checkpoints }
TesseraRaftNode >> isToldOfLosses: aBoolean [
	"Whether my owner's channels keep what I send in its order until the peer has it, and my owner tells me where one did not (checkpointLostTo:), as a node's do; a simulated network loses messages, exchanges them and says nothing. Then I send each entry once, and not with each heartbeat until it is acknowledged: on a path that takes long for them the copies would fill it (TM7's slice 7p)."
	told := aBoolean
]

{ #category : #checkpoints }
TesseraRaftNode >> noteCheckpoint: aCut to: aPeer [
	"My checkpoints through aCut go to aPeer now: { the cut. the rounds left until they go again. those they had }, as many at first as the longest election timeout has, or eight times that where I am told of losses, then twice as many each time, up to eight times."
	| first rounds |
	first := told ifTrue: [ self longestRounds * 8 ] ifFalse: [ self longestRounds ].
	rounds := (underWay includesKey: aPeer)
		ifTrue: [ (underWay at: aPeer) last * 2 min: first * 8 ]
		ifFalse: [ first ].
	underWay at: aPeer put: { aCut. rounds. rounds }
]

{ #category : #checkpoints }
TesseraRaftNode >> install: aMessage from: aSender at: aTime random: aRandom into: someActions [
	"InstallSnapshot (TM4's slice 4b2; a copy per home since TM5's slice 5a1): a leader's checkpoints in place of the entries I lack. Refused for an earlier term; a cut my commit index has reached is answered as held; otherwise my store checks each copy's content against its C and takes them together (installSnapshot:cut:term:by:), I note it ({ #installed. cut }), my commit index reaches the cut, and each home starts from its copy when it next applies. A store that refuses it (withheld, the quota, a failed checksum) leaves me unanswered: the leader sends again with its next heartbeat. Under a fence I validate before I answer, and the answer names no more than is eligible: where the checkpoints took the place of entries that were, those are so no longer, in memory as in my store's record."
	| term cut |
	term := self term.
	(aMessage at: 2) < term ifTrue: [ ^ someActions add: { #send. aSender. { #appended. term. id. false. 0. self heldCopies. aMessage at: 4 } } ].
	self hear: (aMessage at: 3) at: aTime random: aRandom into: someActions.
	cut := aMessage at: 4.
	cut > commitIndex ifTrue: [
		([ store installSnapshot: (aMessage at: 6) cut: cut term: (aMessage at: 5) by: incarnation ]
			on: TesseraStoreRefused
			do: [ :e | e return: nil ]) ifNil: [ ^ self ].
		self lowerEligibleTo: store lastIndex.
		unvalidated := true.
		someActions add: { #installed. cut }.
		self advanceCommitTo: cut into: someActions ].
	self validate.
	someActions add: { #send. aSender. { #appended. term. id. true. cut min: (self eligibleIndex max: store base). self heldCopies. cut } }.
	self restored: cut from: aSender into: someActions
]

{ #category : #fencing }
TesseraRaftNode >> fence: aFence [
	"Write and report under aFence, my incarnation's lease holder (§6.4.3; TesseraLeaseHolder, or anything that answers isLive). I start from my store's record of eligibility: nothing beyond it is eligible until I validate (L1696); without one, nothing after my base."
	| held |
	fence := aFence.
	held := store eligibility.
	held isNil
		ifTrue: [
			eligible := { store base. store termAt: store base }.
			eligibleVote := nil ]
		ifFalse: [
			eligible := { held at: 1. held at: 2 }.
			eligibleVote := { held at: 3. held at: 4 } ]
]

{ #category : #fencing }
TesseraRaftNode >> isUnleased [
	"Whether I am fenced and hold no live lease: I then write nothing durably and report nothing."
	^ fence notNil and: [ fence isLive not ]
]

{ #category : #fencing }
TesseraRaftNode >> validate [
	"Validate the fence after my durable writes and before a report (§6.4.3, the second option of L1686): under a live lease, what my store holds durably now is eligible — my log through its last entry, by index and term, my term and my vote — and my store records it, after the validation (L1697), and my fence is told what it made eligible (validated:, for a world's oracle; TM4's slice 4f3). What is eligible in memory is always what my store's record says (fence: starts from it, a truncation lowers both, lowerEligibleTo:), so the record is written only when the validation changes it, and not read back; and when nothing was written since the last validation (unvalidated false) the same is eligible again without reading my store, whose reads verify checksums: a heartbeat costs no read, save the one in which I record the last commit (recordCommitAtRest). Answers whether the fence validated; without a fence it always does, and nothing is recorded; while my validation is deferred (deferValidation:, 4f's Q10) it does not, and nothing becomes eligible. While a world holds my eligibility from an entry on (holdEligibilityFrom:; §7.3 L2537) my log is eligible no further than the entry before it, or than what was eligible already, and my term and vote as ever."
	| termAndVote last record |
	fence isNil ifTrue: [ ^ true ].
	deferred ifTrue: [ ^ false ].
	fence isLive ifFalse: [ ^ false ].
	unvalidated ifFalse: [
		fence validated: { eligible first. eligible last. eligibleVote first. eligibleVote last } asReadOnlyCopy.
		self recordCommitAtRest.
		^ true ].
	termAndVote := store termAndVote.
	last := (heldFrom notNil and: [ store lastIndex >= heldFrom ])
		ifTrue: [
			(eligible notNil and: [ eligible first >= heldFrom and: [ eligible first <= store lastIndex ] ])
				ifTrue: [ eligible ]
				ifFalse: [ { heldFrom - 1. store termAt: heldFrom - 1 } ] ]
		ifFalse: [ { store lastIndex. store lastTerm } ].
	record := { last first. last last. termAndVote first. termAndVote last }.
	(eligible = { record at: 1. record at: 2 } and: [ eligibleVote = { record at: 3. record at: 4 } ]) ifFalse: [
		eligible := { record at: 1. record at: 2 }.
		eligibleVote := { record at: 3. record at: 4 }.
		self recordCommitWith: record ].
	unvalidated := false.
	fence validated: record asReadOnlyCopy.
	^ true
]

{ #category : #fencing }
TesseraRaftNode >> eligibleIndex [
	"The last index of my log a report may name (L1695): my store's last without a fence."
	fence isNil ifTrue: [ ^ store lastIndex ].
	^ eligible first min: store lastIndex
]

{ #category : #fencing }
TesseraRaftNode >> eligibility [
	"{ { logIndex. logTerm }. { term. vote } } as far as they are eligible, or nil without a fence."
	fence isNil ifTrue: [ ^ nil ].
	^ { eligible. eligibleVote }
]

{ #category : #fencing }
TesseraRaftNode >> recordCommitWith: aRecord [
	"My store records aRecord, what the fence has just validated, and in the same write how far I know my log to be committed (commitPosition; TM9's slice 9a1): so what one voter keeps shows a restoration which entries were committed, also where a majority is lost (§6.4.4, 'Shown committed, by state made from it'). The position is that of the last entry before this one, or earlier; the last of all is recorded once I am at rest (recordCommitAtRest). My store never lowers it, so that I may know less than it after a restart."
	recordedCommit := commitIndex.
	quietRounds := 0.
	store recordEligibility: aRecord committed: commitIndex by: incarnation
]

{ #category : #fencing }
TesseraRaftNode >> recordCommitAtRest [
	"The fence stands and nothing was written since it was validated. Where I know of a later commit than my store records, it goes there in the second round of heartbeats without an entry: while entries come, each one's record tells of the commit before it, and this writes nothing; after the last one it writes once. The heartbeat that finds this waits for the write, as an entry does. Nothing is written while a world's hold (holdEligibilityFrom:) keeps my log's eligibility behind my base."
	(commitIndex > recordedCommit and: [ eligible first >= store base ]) ifFalse: [ ^ self ].
	quietRounds := quietRounds + 1.
	quietRounds < 2 ifTrue: [ ^ self ].
	self recordCommitWith: { eligible first. eligible last. eligibleVote first. eligibleVote last }
]

{ #category : #fencing }
TesseraRaftNode >> revalidate [
	"My owner's call when my fence may have become live with nothing to write (a lease taken): what is durable becomes eligible now, read from my store afresh. Answers whether the fence validated."
	(stopped or: [ role = #crashed ]) ifTrue: [ ^ false ].
	unvalidated := true.
	^ [ self validate ] on: TesseraLogFault do: [ :e | e return: false ]
]

{ #category : #fencing }
TesseraRaftNode >> holdsEligibleVote: aTermAndVote [
	"Whether aTermAndVote { term. vote } is my eligible term and vote; always without a fence."
	fence isNil ifTrue: [ ^ true ].
	^ eligibleVote = aTermAndVote
]

{ #category : #reading }
TesseraRaftNode >> holdsEntryOf: aHome after: anIndex except: someTypes [
	"Whether my log holds an entry of aHome after anIndex, committed or not, of a type that is not one of someTypes: read from there, each entry verified, up to the first such; from at or below my base they are gone (TesseraLogCompacted). My commit index tells less: after a restart it is my base, and a new leader's says nothing of the entries of earlier terms until one of its own term is committed (TesseraHome holdsUndecidedWork)."
	anIndex + 1 to: store lastIndex do: [ :i | | entry |
		entry := store entryAt: i.
		(entry home = aHome and: [ (someTypes includes: entry type) not ]) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #reading }
TesseraRaftNode >> blocksOf: aHome after: anIndex [
	"The payloads of aHome's allocation blocks in my log after anIndex, committed or not, each verified as it is read; from at or below my base they are gone (TesseraLogCompacted). A new leader's log holds every committed entry, and the entries of earlier terms after its commit index commit with the first entry of its own term (Raft's log matching), so a block taken above all of these is disjoint from every earlier one by the committed order of the blocks (§1.1.1; TesseraHome ensureReady)."
	^ ((((anIndex + 1 to: store lastIndex) collect: [ :i | store entryAt: i ]) asArray
		select: [ :each | each home = aHome and: [ each type = #allocationBlock ] ])
		collect: [ :each | each payload ]) asArray
]

{ #category : #fencing }
TesseraRaftNode >> deferValidation: aBoolean [
	"A world's fault #stallValidation (4f's Q10; TM4's slice 4f3): while aBoolean is true my validations fail (validate), so that what I write is reported no further than what was eligible before (L2710–L2712); my owner ends it with false and lets me validate (revalidate)."
	deferred := aBoolean
]

{ #category : #fencing }
TesseraRaftNode >> lowerEligibleTo: anIndex [
	"A truncation from anIndex + 1, or a leader's checkpoint in the log's place: what is eligible in memory goes no further than anIndex, with the term that stands there now, as my store lowers its record (L1696), so that an index whose entry changes is never named before it is validated again. Without a fence nothing is eligible to lower."
	eligible isNil ifTrue: [ ^ self ].
	eligible first >= anIndex ifTrue: [ eligible := { anIndex. store termAt: anIndex } ]
]

{ #category : #checkpoints }
TesseraRaftNode >> heldCopies [
	"My store's verified checkpoints, { home. cut. C } each, in ascending order of home: one for each home of my group whose copy verifies, none when the store holds none or has stopped me (TM4's slice 4b; a copy per home since TM5's slice 5a1). Every answer to an append carries them."
	^ [ store checkpointManifests ] on: TesseraLogFault do: [ :e | e return: #() ]
]

{ #category : #checkpoints }
TesseraRaftNode >> add: someCopies of: aNode to: aCollection [
	"Add { aNode. copy } to aCollection for each of someCopies, or { aNode. nil } when there are none (holders)."
	(someCopies isNil or: [ someCopies isEmpty ]) ifTrue: [ ^ aCollection add: { aNode. nil } asReadOnlyCopy ].
	someCopies do: [ :copy | aCollection add: { aNode. copy } asReadOnlyCopy ]
]

{ #category : #outbox }
TesseraRaftNode >> outboxAccount [
	"The group's outbox account I keep as leader memory (TesseraOutboxAccount; §2.4 L1031 to L1033; TM6's slice 6i)."
	^ outbox ifNil: [ outbox := TesseraOutboxAccount new ]
]

{ #category : #outbox }
TesseraRaftNode >> reserveOutbox: someBytes home: aHome quota: aQuota [
	"As leader, reserve the charge of aHome's effectful transition within the group's outbox quota aQuota before it is proposed (TesseraOutboxAccount reserve:home:quota:): #reserved, #full, or #notLeader where I do not lead, and nothing is proposed."
	self isLeader ifFalse: [ ^ #notLeader ].
	^ self outboxAccount reserve: someBytes home: aHome quota: aQuota
]

{ #category : #outbox }
TesseraRaftNode >> reportOutbox: someBytes home: aHome [
	"aHome's replica on me has applied outbox items of someBytes in all (TesseraOutboxAccount report:home:)."
	self outboxAccount report: someBytes home: aHome
]

{ #category : #outbox }
TesseraRaftNode >> releaseOutbox: aHome [
	"aHome's reserved transition is resolved (TesseraOutboxAccount release:)."
	self outboxAccount release: aHome
]

{ #category : #fencing }
TesseraRaftNode >> holdEligibilityFrom: anIndexOrNil [
	"A world's hold #eligibility, armed for a proposal (TesseraWorld fireHoldFor:payload:at:; §7.3 L2537, 'Run the late commit again across a change of leader'; TM6's slice 6n): from now on my log is eligible no further than the entry before anIndexOrNil — the held entry durable on me, and not eligible, as a stalled storage write leaves it —, while my term and vote are validated as ever, so that I vote, campaign and lead and no report of mine names the held entry or any after it (validate). What was eligible before stays eligible. nil lifts the hold; my owner then lets me validate again (revalidate)."
	heldFrom := anIndexOrNil.
	unvalidated := true
]

{ #category : #proposing }
TesseraRaftNode >> storageAccount [
	"What my store holds by storage class and by home, and what it admits (TesseraStorageAccount; §2.4; TM6's slice 6i2): leader memory, counted from my store's entries."
	^ storage ifNil: [ storage := TesseraStorageAccount on: store outbox: self outboxAccount ]
]

{ #category : #elections }
TesseraRaftNode >> askAt: aTime random: aRandom into: someActions [
	"My election deadline has passed: ask the others whether they would vote for me in the next term, before I raise mine (the vote before the vote). Without a live lease, and while I restore my log after a rebuild, I do not ask: I wait for another deadline. Without a peer there is nobody to ask."
	(self isUnleased or: [ store isRestoring ]) ifTrue: [ ^ self resetDeadline: aTime random: aRandom into: someActions ].
	peers isEmpty ifTrue: [ ^ self campaign: aTime random: aRandom into: someActions ].
	leader := nil.
	supporters := Set new.
	supporters add: id.
	self resetDeadline: aTime random: aRandom into: someActions.
	peers do: [ :each | someActions add: { #send. each. { #preVote. self term + 1. id. store lastIndex. store lastTerm } } ]
]

{ #category : #elections }
TesseraRaftNode >> countSupport: aMessage at: aTime random: aRandom into: someActions [
	"A peer's answer to my question: once a majority would vote for me, I campaign. An answer to an earlier question, of another term, counts for nothing."
	(supporters notNil and: [ (aMessage at: 4) = (self term + 1) and: [ aMessage at: 5 ] ]) ifFalse: [ ^ self ].
	supporters add: (aMessage at: 3).
	supporters size >= self majority ifTrue: [ self campaign: aTime random: aRandom into: someActions ]
]

{ #category : #elections }
TesseraRaftNode >> hear: aLeader at: aTime random: aRandom into: someActions [
	"The leader of my term speaks: I follow it, and want no election for another timeout."
	role := #follower.
	leader := aLeader.
	supporters := nil.
	heardAt := aTime.
	self resetDeadline: aTime random: aRandom into: someActions
]

{ #category : #elections }
TesseraRaftNode >> isUpToDate: aMessage [
	"Whether the log that a request for a vote names, { name. term. id. last index. last term }, is at least as up to date as mine."
	^ (aMessage at: 5) > store lastTerm or: [ (aMessage at: 5) = store lastTerm and: [ (aMessage at: 4) >= store lastIndex ] ]
]

{ #category : #elections }
TesseraRaftNode >> support: aMessage from: aSender into: someActions [
	"PreVote, { #preVote. the next term. id. last index. last term }: whether I, who hear no leader, would vote for aSender in a term that I am not in yet. { #preVoted. my term. id. the term asked about. yes or no }: my term, so that one that is behind learns of it. I promise nothing by it, write nothing and stay in my term, so nothing of it is to be validated."
	someActions add: { #send. aSender. { #preVoted. self term. id. aMessage at: 2. ((aMessage at: 2) > self term and: [ store isRestoring not ]) and: [ self isUpToDate: aMessage ] } }
]

{ #category : #replication }
TesseraRaftNode >> propose: aType home: aHome payload: someBytes term: aTermOrNil into: someActions [
	"propose:home:payload:into: in that term alone, the one in which the home read what the entry rests on; nil in any other, as where I do not lead, and for an entry that names none (§2.1: what a leader evaluated in one term stands for that term)."
	(role = #leader and: [ aTermOrNil = self term ]) ifFalse: [ ^ nil ].
	^ self propose: aType home: aHome payload: someBytes into: someActions
]
