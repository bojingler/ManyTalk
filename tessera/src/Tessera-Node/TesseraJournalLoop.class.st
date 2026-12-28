"I am the loop of the non-production journal's process (TESSERA §6.4.5 L1789; §6.4.1, §6.4.2; TM6's slice 6k2): I own a test journal (TesseraTestJournal) and a test recipient (TesseraTestRecipient, of the mode my process was started with), their records (TesseraJournalRecords over the process's data directory) and the connections of their machine (TesseraConnections), and I run in the one process that holds them, as the identity authority's loop does (TesseraNodeLoop run: runs me).

Whoever speaks to me proved its machine and its role (TM7's slice 7d; TesseraWireRoles admitsAtJournal:): a replica calls the journal on a channel to the journal's role and the recipient on one to the recipient's, and a call on the other's channel ends it; a caller, which only a harness is here, may ask for the notes and for nothing else.

Each pass steps the connections and answers every whole request that an open channel holds, at most sixteen of each, on the same channel (TesseraJournalWire): a leader's call is performed on the journal or the recipient as a simulated world performs it (TesseraWorldDispatch perform:), recorded and synced before it is answered — [1, micros, home, target, operation, arguments, answer], micros the continuous clock's (hood item H13), which compares across the processes of one machine — and noted; the notes are answered notesPerAnswer at a time. At my start the records are replayed in order on fresh doubles, each answer checked against the one recorded (a difference, or a record that does not read, stops me: TesseraLogFault), so that a journal killed and started again over its data directory holds what it registered, authorized and was reported, the recipient its orders, and both their notes, as a durable journal outside image rollback does (§6.4.1 L1605). No fault is injected here: the end of my process is the outage. A request the wire does not read, or a damaged frame (§7.3), ends its channel alone."
Class {
	#name : #TesseraJournalLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'journal', 'recipient', 'records', 'notes', 'connections', 'port', 'stopped', 'keeper' ],
	#category : 'Tessera-Node'
}

{ #category : #answering }
TesseraJournalLoop >> answerTo: aPayload [
	"The answer's bytes to one request: a leader's call performed (call:), or the notes from an index on (notesFrom:)."
	^ self answerToRequest: (TesseraJournalWire requestFrom: aPayload)
]

{ #category : #performing }
TesseraJournalLoop >> call: aCall [
	"Perform a leader's call { home. target. operation. arguments. token }, record it, synced, before it is answered (TesseraJournalRecords append:), and note it: answers its answer."
	| answer note |
	answer := self perform: aCall.
	note := TesseraJournalWire readOnly: { SystemClock continuousMicros. aCall first. aCall at: 2. aCall at: 3. (aCall at: 4) asArray. answer asArray }.
	records append: { 1 } , (TesseraJournalWire noteStructure: note).
	notes add: note.
	^ note last
]

{ #category : #running }
TesseraJournalLoop >> isStopped [
	^ stopped
]

{ #category : #running }
TesseraJournalLoop >> keeper: aKeeper [
	"Before I start: what keeps my machine's credential current (TesseraCredentialKeeper), over my connections; I step it in each pass."
	keeper := aKeeper
]

{ #category : #accessing }
TesseraJournalLoop >> journal [
	"The test journal (tests)."
	^ journal
]

{ #category : #connections }
TesseraJournalLoop >> listenOn: aPort [
	"Listen at the place aPort (TesseraConnections), on loopback 0 for a port the system chooses, for replicas and a harness's callers (TesseraWireRoles admitsAtJournal:); answer the port."
	connections endIdleAfter: TesseraConnections idleMicros.
	port := connections listenOn: aPort admitting: [ :context | TesseraWireRoles admitsAtJournal: context ] whenOpen: nil.
	^ port
]

{ #category : #accessing }
TesseraJournalLoop >> notes [
	"Every call noted, { micros. home. target. operation. arguments. answer } each, in order, read-only at every level."
	^ notes asArray asReadOnlyCopy
]

{ #category : #answering }
TesseraJournalLoop >> notesFrom: anIndex [
	"The notes from the anIndex-th on, at most notesPerAnswer of them, and whether more remain."
	| last |
	last := notes size min: anIndex + TesseraJournalWire notesPerAnswer - 1.
	^ TesseraJournalWire
		notesBytes: (anIndex > notes size ifTrue: [ #() ] ifFalse: [ (notes copyFrom: anIndex to: last) asArray ])
		more: last < notes size
]

{ #category : #running }
TesseraJournalLoop >> restMillis [
	"How long I may rest now if no connection ends the rest before (TesseraNodeLoop class >> run:): until my connections or my keeper have something due."
	| kept |
	kept := keeper isNil ifTrue: [ nil ] ifFalse: [ keeper restMillis ].
	^ kept isNil ifTrue: [ connections restMillis ] ifFalse: [ connections restMillis min: kept ]
]

{ #category : #running }
TesseraJournalLoop >> pass [
	"One round: the connections stepped, then every open channel's whole requests answered."
	stopped ifTrue: [ ^ self ].
	connections step.
	keeper isNil ifFalse: [ keeper step ].
	connections read: connections accepted do: [ :link :payload | connections write: (self answerTo: payload from: link) to: link ]
]

{ #category : #performing }
TesseraJournalLoop >> perform: aCall [
	"The answer of the journal or the recipient to { home. target. operation. arguments }, as a simulated world gives it (TesseraWorldDispatch perform:'s mapping), read-only."
	| operation arguments |
	operation := aCall at: 3.
	arguments := aCall at: 4.
	(aCall at: 2) = #recipient ifTrue: [ ^ (recipient create: arguments first instruction: (arguments at: 2) order: (arguments at: 3)) asReadOnlyCopy ].
	operation = #register: ifTrue: [ ^ journal register: arguments first ].
	operation = #authorize: ifTrue: [ ^ journal authorize: arguments first ].
	operation = #report:attempt:outcome:evidence: ifTrue: [ ^ journal report: arguments first attempt: (arguments at: 2) outcome: (arguments at: 3) evidence: (arguments at: 4) ].
	operation = #acknowledge: ifTrue: [ ^ journal acknowledge: arguments first ].
	operation = #lookup: ifTrue: [ ^ journal statusOf: arguments first ].
	^ #(#unknownOperation)
]

{ #category : #accessing }
TesseraJournalLoop >> port [
	^ port
]

{ #category : #accessing }
TesseraJournalLoop >> recipient [
	"The test recipient (tests)."
	^ recipient
]

{ #category : #replay }
TesseraJournalLoop >> replay: aRecord [
	"Perform a record again on the doubles, at my start, and note it as it was noted; a record that does not read, or whose answer differs from the one recorded, stops me (TesseraLogFault)."
	| note answer |
	(aRecord isArray and: [ aRecord notEmpty and: [ aRecord first = 1 ] ]) ifFalse: [ ^ TesseraLogFault new signal: 'a journal record of another kind' ].
	note := [ TesseraJournalWire noteFrom: aRecord allButFirst ] on: TesseraFrameError do: [ :e | ^ TesseraLogFault new signal: 'a journal record that does not read: ' , e messageText ].
	answer := self perform: { note at: 2. note at: 3. note at: 4. note at: 5 }.
	(TesseraTce encode: (TesseraJournalWire encoded: answer asArray)) = (TesseraTce encode: (TesseraJournalWire encoded: (note at: 6)))
		ifFalse: [ ^ TesseraLogFault new signal: 'a journal record replays to another answer' ].
	notes add: note
]

{ #category : #running }
TesseraJournalLoop >> start [
	"Nothing to begin (TesseraNodeLoop run: starts every loop): the records were replayed when I was made."
	^ self
]

{ #category : #accessing }
TesseraJournalLoop >> status [
	"{ port. how many calls are noted. how many channels are open. how many orders the recipient made }, read-only."
	^ { port. notes size. connections openCount. recipient orderCount } asReadOnlyCopy
]

{ #category : #running }
TesseraJournalLoop >> stop [
	"Stop: every connection closed and nobody listening, the records detached (what they hold staying)."
	stopped := true.
	connections isNil ifFalse: [ connections close ].
	records detach
]

{ #category : #'instance creation' }
TesseraJournalLoop class >> records: someRecords recipient: aMode connections: someConnections [
	"The loop over someRecords (TesseraJournalRecords), its doubles rebuilt by replaying them, the recipient of aMode (#idempotent, #nonIdempotent or #seenBeforeCreate; TesseraTestRecipient), over someConnections (TesseraConnections), whose machine is certified as journal and recipient; nil for a loop that is asked without a connection (tests)."
	^ self new setRecords: someRecords recipient: aMode connections: someConnections
]

{ #category : #answering }
TesseraJournalLoop >> answerTo: aPayload from: aLink [
	"The answer's bytes to one request that came on aLink; one that its peer may not make (TesseraWireRoles; §6.5.3) is a TesseraFrameError, which ends the channel."
	| request refusal |
	request := TesseraJournalWire requestFrom: aPayload.
	refusal := TesseraWireRoles refusalOfJournalRequest: request over: aLink channel.
	refusal isNil ifFalse: [ ^ TesseraFrameError new signal: refusal ].
	^ self answerToRequest: request
]

{ #category : #answering }
TesseraJournalLoop >> answerToRequest: aRequest [
	| call |
	aRequest first = #notes ifTrue: [ ^ self notesFrom: (aRequest at: 2) ].
	call := aRequest at: 2.
	^ TesseraJournalWire answerBytes: (self call: call) home: call first token: (call at: 5)
]

{ #category : #accessing }
TesseraJournalLoop >> connections [
	"The connections of my process, for which TesseraNodeLoop run: rests between passes."
	^ connections
]

{ #category : #initialization }
TesseraJournalLoop >> setRecords: someRecords recipient: aMode connections: someConnections [
	(#(#idempotent #nonIdempotent #seenBeforeCreate) includes: aMode) ifFalse: [ ^ Error new signal: 'a test recipient is #idempotent, #nonIdempotent or #seenBeforeCreate' ].
	recipient := TesseraTestRecipient perform: aMode.
	journal := TesseraTestJournal forIdempotentRecipient: recipient isIdempotent.
	records := someRecords.
	notes := OrderedCollection new.
	connections := someConnections.
	port := 0.
	stopped := false.
	records records do: [ :each | self replay: each ]
]
