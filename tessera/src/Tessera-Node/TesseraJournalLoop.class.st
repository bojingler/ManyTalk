"I am the loop of the non-production journal's process (TESSERA §6.4.5 L1778; §6.4.1, §6.4.2; TM6's slice 6k2): I own a test journal (TesseraTestJournal) and a test recipient (TesseraTestRecipient, of the mode my process was started with), their records (TesseraJournalRecords over the process's data directory), the listener nodes and callers connect to, and their connections, and I run in the one process that holds them, as the identity authority's loop does (TesseraNodeLoop run: runs me). Each pass takes new connections (at most four a pass) and reads the whole requests each holds (TesseraFrameReader, never waiting; at most 16 a connection), answering each on the same connection (TesseraJournalWire): a leader's call is performed on the journal or the recipient as a simulated world performs it (TesseraWorldDispatch perform:), recorded and synced before it is answered — [1, micros, home, target, operation, arguments, answer], micros the continuous clock's (hood item H13), which compares across the processes of one machine — and noted; a caller's request for the notes is answered from them, notesPerAnswer at a time. At my start the records are replayed in order on fresh doubles, each answer checked against the one recorded (a difference, or a record that does not read, stops me: TesseraLogFault), so that a journal killed and started again over its data directory holds what it registered, authorized and was reported, the recipient its orders, and both their notes, as a durable journal outside image rollback does (§6.4.1 L1594). No fault is injected here: the end of my process is the outage. A request the wire does not read, or a damaged frame (§7.3), ends its connection alone."
Class {
	#name : #TesseraJournalLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'journal', 'recipient', 'records', 'notes', 'listener', 'port', 'readers', 'stopped' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraJournalLoop class >> records: someRecords recipient: aMode [
	"The loop over someRecords (TesseraJournalRecords), its doubles rebuilt by replaying them, the recipient of aMode (#idempotent, #nonIdempotent or #seenBeforeCreate; TesseraTestRecipient)."
	^ self new setRecords: someRecords recipient: aMode
]

{ #category : #connections }
TesseraJournalLoop >> acceptCallers [
	"Take the connections made since the last pass, at most four a pass."
	listener isNil ifTrue: [ ^ self ].
	4 timesRepeat: [ | socket |
		socket := listener acceptTimeout: 0.
		socket isNil ifTrue: [ ^ self ].
		readers add: (TesseraFrameReader on: socket) ]
]

{ #category : #answering }
TesseraJournalLoop >> answerTo: aPayload [
	"The answer's bytes to one request: a leader's call performed (call:), or the notes from an index on (notesFrom:)."
	| request call |
	request := TesseraJournalWire requestFrom: aPayload.
	request first = #notes ifTrue: [ ^ self notesFrom: (request at: 2) ].
	call := request at: 2.
	^ TesseraJournalWire answerBytes: (self call: call) home: call first token: (call at: 5)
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

{ #category : #connections }
TesseraJournalLoop >> closeAll [
	readers do: [ :each | each close ].
	readers := OrderedCollection new.
	listener isNil ifFalse: [ listener close ].
	listener := nil
]

{ #category : #connections }
TesseraJournalLoop >> drop: aReader [
	readers remove: aReader ifAbsent: [ nil ].
	aReader close
]

{ #category : #running }
TesseraJournalLoop >> isStopped [
	^ stopped
]

{ #category : #accessing }
TesseraJournalLoop >> journal [
	"The test journal (tests)."
	^ journal
]

{ #category : #connections }
TesseraJournalLoop >> listenOn: aPort [
	"Listen on the loopback port aPort, 0 for one the system chooses; answer the port."
	listener := NetListener on: aPort.
	port := listener port.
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
TesseraJournalLoop >> pass [
	"One round: new connections, then every connection's whole requests answered."
	stopped ifTrue: [ ^ self ].
	self acceptCallers.
	self readCallers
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

{ #category : #connections }
TesseraJournalLoop >> read: aReader [
	"At most 16 requests of one connection, each answered on it at once."
	16 timesRepeat: [ | payload |
		payload := aReader nextPayload.
		payload isNil ifTrue: [ ^ self ].
		TesseraFrames write: (self answerTo: payload) on: aReader socket ]
]

{ #category : #connections }
TesseraJournalLoop >> readCallers [
	"The whole requests every connection holds, each answered on it; a connection that ends, carries a damaged frame (§7.3) or a request the wire does not read, or cannot take its answer, is closed alone."
	readers copy do: [ :each |
		[ self read: each ]
			on: NetError, TesseraFrameError
			do: [ :e | e return: (self drop: each) ] ]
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

{ #category : #initialization }
TesseraJournalLoop >> setRecords: someRecords recipient: aMode [
	(#(#idempotent #nonIdempotent #seenBeforeCreate) includes: aMode) ifFalse: [ ^ Error new signal: 'a test recipient is #idempotent, #nonIdempotent or #seenBeforeCreate' ].
	recipient := TesseraTestRecipient perform: aMode.
	journal := TesseraTestJournal forIdempotentRecipient: recipient isIdempotent.
	records := someRecords.
	notes := OrderedCollection new.
	listener := nil.
	port := 0.
	readers := OrderedCollection new.
	stopped := false.
	records records do: [ :each | self replay: each ]
]

{ #category : #running }
TesseraJournalLoop >> start [
	"Nothing to begin (TesseraNodeLoop run: starts every loop): the records were replayed when I was made."
	^ self
]

{ #category : #accessing }
TesseraJournalLoop >> status [
	"{ port. how many calls are noted. how many connections I hold. how many orders the recipient made }, read-only."
	^ { port. notes size. readers size. recipient orderCount } asReadOnlyCopy
]

{ #category : #running }
TesseraJournalLoop >> stop [
	"Stop: every connection and the listener closed, the records detached (what they hold staying)."
	stopped := true.
	self closeAll.
	records detach
]
