"I write a simulated run as a history in the format of tessera/docs/history-format.md, the only interface to the checker written apart from the implementation (TESSERA §7.1, §7.2, §7.8; TESSERA's decision T27): a header, then the callers' invocations and the replies they received, the replies and deliveries dropped, the faults injected — in the order of their simulated time, numbered by seq (timedPairsFor:log:) —, then the committed log's entries, each record decoded. linesFor:log:entries:configurations:voters: answers the lines, one JSON object each, for the group's homes in the order they opened (linesFor:log:entries:configuration:voters: for one); linesFor:log:groups: for several groups. Values are written as the format says: Integers as numbers ({""int"": …} past 2^53), Strings as strings, Symbols as {""sym"": …}, ByteArrays as {""hex"": …}, Arrays as arrays, live references as {""ref"": oid hex, ""timeline"": …}; a rejection's detail of reasons 5, 10 and 11, a list of its elements (edition 18 R7), as an array of them (detail:; slice 5q, before which no such detail could be written). I write the format's version 2 (TM4's slice 4g), unless told version: 1 to 12; the simulated world tells me the version it writes (TesseraWorld historyLines: version 12 since TM6's slice 6o; version 13, of several lineages, linesFor: alone, TM9), the node caller version 5, or 10 for its retirement and drain runs (TesseraNodeCaller). Version 1 is the version the checker read before version 2. Version 2 adds the home's first reservations and the retirement intervals to the header (profileOf:), the responses closedSession, retiredRequest and sessionRetired, and the records of retirement (each key mapped back from the digest the RET names to the key of the completion it retires, keysByDigest), session control, ticks, checkpoint control and further ranges. Version 3 (TM5's slice 5a4) writes several homes of one group: the header lists the homes, each with its operation specification, initial state and first reservations (homeOf:); each invocation names its home, the event's seventh element; a binding and a query carry their declared dependencies (declared:); and a home's creation is a placementControl entry, homeCreate (§2.1), where versions 1 and 2 write an installation. Version 4 (TM5's follow-up slice 5j) writes several groups: the header lists each group with its voters and its homes as version 3 lists them, and each entry names its group, whose index and term it carries (entry:group:); a version 4 history of one group means what version 3's does. Version 5 (slice 5q; TESSERA v1.6 §1.3 L582, §2.1 L918, L923) writes version 4's layout for every shape, one home included, a completion's dependency set as its dependencies, { oid. version } each, the TRN's expected versions (dependencies:), and an observation of publication as an entry of type publicationObservation. Versions 6 to 8 add the authority's further reservations as events, a certified range's closure (closeRange) and a run's compaction (compactRange). Version 9 (TM6's slice 6h) adds the profile's dispatch and recipient (recipient, the world's test recipient's mode, or nil where the run has none: recipient:), the outbox's control transitions (OBC, outboxControl) and the leaders' calls to the test journal and recipient as journal and recipient events (dispatchPairs:, from the world's log). Version 10 (TM6's slice 6j) adds stock-1's sellOneFor:andOneFor:, two effects in one request, which I write as any request: nothing of my own changes. Version 11 (TM6's slice 6m) adds the test's forget of an effect at the journal, and version 12 (TM6's slice 6o) the attempt and the time of sending of a call to the recipient (dispatchPairs:) and three requests of shop-2, which I write as any request. Versions 1 and 2 write the first home alone. The shop of the simulated cases is the operation specification shop-2 from version 2, shop-1 in version 1 (operationsOf:). Revisions are counted per home (revisions), OIDs published across homes (published: an OID names its home)."
Class {
	#name : #TesseraHistoryWriter,
	#superclass : #IdentityObject,
	#instVars : [ 'published', 'revisions', 'version', 'keysByDigest', 'recipient', 'lineage', 'fenced', 'inService' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraHistoryWriter class >> new [
	^ self basicNew setUp
]

{ #category : #json }
TesseraHistoryWriter >> array: someValues [
	^ TesseraJsonText text: '[' , (self join: (someValues collect: [ :each | self render: each ])) , ']'
]

{ #category : #records }
TesseraHistoryWriter >> binding: aBinding [
	"BIND [11, receiver, operation, arguments, preconditions, declared]; version 3 writes its declared dependencies too (declared:)."
	| operation pairs |
	operation := aBinding at: 3.
	pairs := OrderedCollection new.
	pairs add: 'receiver' -> (TesseraTce hexOf: ((aBinding at: 2) at: 3)).
	operation first = 1
		ifTrue: [ pairs add: 'selector' -> (operation at: 2) asString ]
		ifFalse: [
			pairs add: 'selector' -> '<block>'.
			pairs add: 'block' -> (TesseraTce hexOf: ((operation at: 2) at: 2)) ].
	pairs add: 'args' -> (self array: ((aBinding at: 4) collect: [ :each | self structure: each ])).
	version >= 3 ifTrue: [ pairs add: 'declared' -> (self declared: (aBinding size >= 6 ifTrue: [ aBinding at: 6 ] ifFalse: [ #() ])) ].
	^ self object: pairs asArray
]

{ #category : #records }
TesseraHistoryWriter >> entry: anEntry [
	"A committed entry and its record decoded. A home's creation (its record of code 65) is written as type installation in versions 1 and 2, and as placementControl from version 3 (§2.1: HomeCreate is a PlacementControl transition), whatever type an older log gave it. An observation of publication (its record of code 77) is written as type strictObservation in versions 3 and 4, and as publicationObservation from version 5 (slice 5q), whatever type its log gave it: since slice 5o its log type is publicationObservation (TESSERA v1.6 L918)."
	| payload revision type |
	payload := TesseraTce decode: anEntry payload.
	revision := (revisions at: anEntry home ifAbsent: [ 0 ]) + ((self isRepeated: payload) ifTrue: [ 0 ] ifFalse: [ 1 ]).
	revisions at: anEntry home put: revision.
	type := payload first = 65
		ifTrue: [ version >= 3 ifTrue: [ 'placementControl' ] ifFalse: [ 'installation' ] ]
		ifFalse: [
			payload first = 77
				ifTrue: [ version >= 5 ifTrue: [ 'publicationObservation' ] ifFalse: [ 'strictObservation' ] ]
				ifFalse: [ anEntry type asString ] ].
	^ { 'kind' -> 'entry'. 'index' -> anEntry index. 'term' -> anEntry term. 'home' -> anEntry home. 'type' -> type. 'revision' -> revision. 'record' -> (self record: payload) }
]

{ #category : #writing }
TesseraHistoryWriter >> eventPairs: anEvent [
	"The pairs of a history event, or nil for one the format does not carry. Version 3 names an invocation's home, the event's seventh element (TesseraWorld's invoke:operation:node:home:at:replyTo:)."
	| kind |
	kind := anEvent at: 2.
	kind = #invoke ifTrue: [ | pairs |
		pairs := self invocation: anEvent.
		(pairs isNil or: [ version < 3 ]) ifTrue: [ ^ pairs ].
		anEvent size >= 7 ifFalse: [ ^ TesseraEncodingError new signal: 'the history format''s version 3 needs the home of every invocation' ].
		^ pairs , { 'home' -> (anEvent at: 7) } , self lineagePairs ].
	kind = #reply ifTrue: [
		(anEvent at: 4) class == TesseraResponse ifFalse: [ ^ nil ].
		^ { 'kind' -> 'reply'. 'connection' -> (self connection: anEvent). 'attempt' -> ('d' , (self connection: anEvent) printString). 'response' -> (self response: (anEvent at: 4)) } ].
	kind = #dropped ifTrue: [ ^ { 'kind' -> 'dropped'. 'connection' -> (self connection: anEvent). 'attempt' -> ('d' , (self connection: anEvent) printString). 'what' -> 'reply' } ].
	kind = #undelivered ifTrue: [ ^ { 'kind' -> 'dropped'. 'connection' -> (self connection: anEvent). 'attempt' -> ('d' , (self connection: anEvent) printString). 'what' -> 'delivery' } ].
	^ nil
]

{ #category : #writing }
TesseraHistoryWriter >> faultPairs: aLogLine [
	"{ time. #fault. what. ... }: a fault, for the reader."
	| what |
	what := aLogLine at: 3.
	^ { 'kind' -> 'fault'. 'what' -> what asString. 'node' -> ((aLogLine size >= 4 and: [ (aLogLine at: 4) isInteger ]) ifTrue: [ aLogLine at: 4 ] ifFalse: [ nil ]). 'detail' -> (aLogLine copyFrom: 3 to: aLogLine size) printString } , self lineagePairs
]

{ #category : #records }
TesseraHistoryWriter >> invocation: anEvent [
	"{ time. #invoke. delivery. node. operation. request. home }: the pairs of an invoke event; nil for the opening of the home, which no caller sends. A request to close a session is written as op close with its session, its requester (authority for the authority's certification relayed) and whether it carries the certification (isCertification:of:); the checker's format takes it with its version 2 (TM4's slice 4g). A query's binding carries the QUERY's declared dependencies, which version 3 writes (binding:)."
	| request op |
	(anEvent at: 5) = #open ifTrue: [ ^ nil ].
	request := anEvent at: 6.
	op := anEvent at: 5.
	op = #closeSession: ifTrue: [
		^ { 'kind' -> 'invoke'.
			'caller' -> (request requester ifNil: [ 'authority' ] ifNotNil: [ :bytes | bytes asString ]).
			'connection' -> (self connection: anEvent).
			'attempt' -> ('d' , (self connection: anEvent) printString).
			'op' -> 'close'.
			'node' -> (anEvent at: 4).
			'session' -> request session.
			'certified' -> (self isCertification: request statement of: request session) } ].
	op = #readStale: ifTrue: [ | query |
		query := TesseraTce decode: request first.
		^ { 'kind' -> 'invoke'. 'caller' -> 'query'. 'connection' -> (self connection: anEvent). 'attempt' -> ('d' , (self connection: anEvent) printString). 'op' -> 'readStale'. 'node' -> (anEvent at: 4). 'query' -> (self queryBinding: query). 'minimum' -> (request last ifNotNil: [ :position | self object: { 'lineage' -> position first. 'timeline' -> (position at: 2). 'revision' -> (position at: 3) } ]) } ].
	op = #query: ifTrue: [ | query |
		query := TesseraTce decode: request.
		^ { 'kind' -> 'invoke'. 'caller' -> 'query'. 'connection' -> (self connection: anEvent). 'attempt' -> ('d' , (self connection: anEvent) printString). 'op' -> 'query'. 'node' -> (anEvent at: 4). 'query' -> (self queryBinding: query) } ].
	^ { 'kind' -> 'invoke'.
		'caller' -> ((TesseraTce decode: request key) at: 4) asString.
		'connection' -> (self connection: anEvent).
		'attempt' -> ('d' , (self connection: anEvent) printString).
		'op' -> (op = #lookUp: ifTrue: [ 'lookup' ] ifFalse: [ 'request' ]).
		'node' -> (anEvent at: 4).
		'key' -> (self key: (TesseraTce decode: request key)).
		'binding' -> (self binding: (TesseraTce decode: request binding)) }
]

{ #category : #json }
TesseraHistoryWriter >> join: someStrings [
	"someStrings separated by commas, built in one pass (a StringBuilder)."
	| out var first |
	out := StringBuilder new.
	first := true.
	someStrings do: [ :each |
		first ifFalse: [ out nextPut: $, ].
		out nextPutAll: each.
		first := false ].
	^ out contents
]

{ #category : #records }
TesseraHistoryWriter >> key: aKey [
	"KEY [10, timeline, home, caller, session, token]."
	^ self object: { 'caller' -> (aKey at: 4) asString. 'session' -> (aKey at: 5). 'token' -> (aKey at: 6) asString }
]

{ #category : #writing }
TesseraHistoryWriter >> linesFor: aHistory log: aLog entries: someEntries configuration: aConfiguration voters: aCount [
	"The history of a run of one home (linesFor:log:entries:configurations:voters:)."
	^ self linesFor: aHistory log: aLog entries: someEntries configurations: { aConfiguration } voters: aCount
]

{ #category : #json }
TesseraHistoryWriter >> object: somePairs [
	"A JSON object of key -> value associations, in their order."
	^ TesseraJsonText text: '{' , (self join: (somePairs collect: [ :each | (self string: each key) , ':' , (self render: each value) ])) , '}'
]

{ #category : #records }
TesseraHistoryWriter >> outcome: anOutcome [
	"RES [20, 1, 1, value] or REJ [21, reason, detail] (detail:)."
	anOutcome first = 20 ifTrue: [ ^ self object: { 'kind' -> 'committed'. 'result' -> (self structure: (anOutcome at: 4)) } ].
	^ self object: { 'kind' -> 'rejected'. 'reason' -> (anOutcome at: 2). 'detail' -> (self detail: (anOutcome at: 3)) }
]

{ #category : #records }
TesseraHistoryWriter >> record: aPayload [
	"The record of a committed entry as the format writes it. Version 1: a SessionClose (SCL, 75) as { session } and a compaction (SRT, 76) as { session. disposition }, the shapes version 1's reader took, and a record the format does not know by its code. Version 2 (TM4's slice 4g): a retirement (RET, 74) as its keys, each mapped back from its digest to the key of the completion it retires, with its disposition; session control as { control: close | compact ... }; a tick (TCK, 70); checkpoint control (CPT 72, INC 73); a further range (RSV, 79). Version 3 (TM5's slice 5a4): the same, a home's creation (65) as { control: homeCreate. root. published }, and an observation of publication (OBP, 77; TM5's slice 5e1) as { observation: publication }, which records its revision alone, the entry's revision. Version 5 (slice 5q): a completion's record also carries its dependency set (dependencies:), the TRN's expected versions."
	| code |
	code := aPayload first.
	code = 69 ifTrue: [ ^ self object: #() ].
	code = 68 ifTrue: [ ^ self object: { 'term' -> (aPayload at: 3). 'serials' -> (self value: { aPayload at: 4. aPayload at: 5 }). 'effects' -> (self value: { aPayload at: 6. aPayload at: 7 }) } ].
	code = 65 ifTrue: [ | oids pairs |
		oids := (TesseraHomeEntries versionsOf: aPayload) collect: [ :each | TesseraObjectVersions oidOf: each ].
		published addAll: oids.
		pairs := { 'root' -> (TesseraTce hexOf: (aPayload at: 3)). 'published' -> (self array: (oids collect: [ :each | TesseraTce hexOf: each ])) }.
		^ self object: (version >= 3 ifTrue: [ { 'control' -> 'homeCreate' } , pairs ] ifFalse: [ pairs ]) ].
	code = 64 ifTrue: [ | oids fresh pairs |
		keysByDigest at: (TesseraRecords digestOf: (aPayload at: 2)) put: (aPayload at: 2).
		oids := (TesseraHomeEntries versionsOf: aPayload) collect: [ :each | TesseraObjectVersions oidOf: each ].
		fresh := oids reject: [ :each | published includes: each ].
		published addAll: oids.
		pairs := {
			'key' -> (self key: (aPayload at: 2)).
			'binding' -> (self binding: (aPayload at: 3)).
			'outcome' -> (self outcome: (aPayload at: 4)).
			'published' -> (self array: (fresh collect: [ :each | TesseraTce hexOf: each ])).
			'changed' -> (self array: ((oids reject: [ :each | fresh includes: each ]) collect: [ :each | TesseraTce hexOf: each ])).
			'effects' -> (self array: ((aPayload at: 6) collect: [ :each | self object: { 'ordinal' -> each first. 'effectId' -> (TesseraTce hexOf: (each at: 2)). 'instruction' -> (self structure: (each at: 3)) } ])) }.
		^ self object: (version >= 5
			ifTrue: [ pairs , { 'dependencies' -> (self dependencies: (aPayload size >= 9 ifTrue: [ aPayload at: 9 ] ifFalse: [ #() ])) } ]
			ifFalse: [ pairs ]) ].
	code = 66 ifTrue: [ | observation |
		observation := TesseraHomeEntries recordOf: (aPayload at: 2).
		(observation at: 2) = 1 ifTrue: [ ^ self object: { 'observation' -> 'status'. 'key' -> (self key: (observation at: 3)). 'answer' -> (observation at: 5) } ].
		^ self object: { 'observation' -> 'read'. 'query' -> (TesseraTce hexOf: (observation at: 3)). 'result' -> (self outcome: (observation at: 5)) } ].
	(code = 77 and: [ version >= 3 ]) ifTrue: [ ^ self object: { 'observation' -> 'publication' } ].
	version >= 2 ifTrue: [ ^ self recordOfVersion2: aPayload ].
	code = 75 ifTrue: [ ^ self object: { 'session' -> (aPayload at: 3) } ].
	code = 76 ifTrue: [ ^ self object: { 'session' -> (aPayload at: 3). 'disposition' -> ((aPayload at: 4) = 2 ifTrue: [ 'hadAdmissions' ] ifFalse: [ 'noAdmissions' ]) } ].
	^ self object: { 'code' -> code }
]

{ #category : #json }
TesseraHistoryWriter >> render: aValue [
	"A piece of JSON: rendered text as it stands, a number, or a string quoted."
	(aValue isKindOf: TesseraJsonText) ifTrue: [ ^ aValue text ].
	aValue isNil ifTrue: [ ^ 'null' ].
	aValue == true ifTrue: [ ^ 'true' ].
	aValue == false ifTrue: [ ^ 'false' ].
	aValue isInteger ifTrue: [ ^ aValue printString ].
	^ self string: aValue asString
]

{ #category : #records }
TesseraHistoryWriter >> response: aResponse [
	"A response the caller received, as the format writes it; a retired request's and a retired session's disposition as the format names it, in both versions (version 1's reader takes them); a rejection's and a query failure's detail as detail: writes it."
	| kind |
	kind := aResponse kind.
	kind = #committed ifTrue: [ ^ self object: ({ 'kind' -> 'committed'. 'result' -> (self structure: (aResponse outcomeRecord at: 4)). 'revision' -> aResponse revision. 'receipt' -> (self value: aResponse receipt) } , (self lineagesOf: aResponse)) ].
	kind = #rejected ifTrue: [ ^ self object: ({ 'kind' -> 'rejected'. 'reason' -> aResponse reason. 'detail' -> (self detail: (aResponse outcomeRecord at: 3)). 'revision' -> aResponse revision. 'receipt' -> (self value: aResponse receipt) } , (self lineagesOf: aResponse)) ].
	kind = #unrecorded ifTrue: [ ^ self object: { 'kind' -> 'unrecorded'. 'revision' -> aResponse revision } ].
	kind = #redirect ifTrue: [ ^ self object: { 'kind' -> 'redirect'. 'leader' -> aResponse text } ].
	kind = #notAdmitted ifTrue: [ ^ self object: { 'kind' -> 'notAdmitted'. 'reason' -> aResponse text asString } ].
	kind = #read ifTrue: [ ^ self object: ({ 'kind' -> 'read'. 'result' -> (self structure: (aResponse outcomeRecord at: 4)). 'revision' -> aResponse revision } , (self lineagesOf: aResponse)) ].
	kind = #stale ifTrue: [ ^ self object: { 'kind' -> 'stale'. 'result' -> (self structure: (aResponse outcomeRecord at: 4)). 'revision' -> aResponse revision. 'timeline' -> aResponse timelineRead. 'lineage' -> aResponse lineageRead } ].
	kind = #queryFailed ifTrue: [ ^ self object: { 'kind' -> 'queryFailed'. 'reason' -> aResponse reason. 'detail' -> (self detail: (aResponse outcomeRecord at: 3)) } ].
	(kind = #retiredRequest or: [ kind = #sessionRetired ]) ifTrue: [
		^ self object: ({ 'kind' -> kind asString. 'disposition' -> (aResponse disposition ifNotNil: [ :disposition | (disposition asString copyFrom: 1 to: 1) asLowercase , (disposition asString copyFrom: 2 to: disposition size) ]) } , (self lineagesOf: aResponse)) ].
	^ self object: { 'kind' -> kind asString }
]

{ #category : #initialization }
TesseraHistoryWriter >> setUp [
	published := Set new.
	revisions := Dictionary new.
	version := 2.
	keysByDigest := Dictionary new.
	fenced := Set new.
	inService := Set new
]

{ #category : #json }
TesseraHistoryWriter >> string: aString [
	"aString as a JSON string: quotes, backslashes and control characters escaped; built in one pass (a StringBuilder), so that a large value, the result bound's hex, is written in linear time."
	| out |
	out := StringBuilder new.
	out nextPut: $".
	aString do: [ :each | | code |
		code := each asInteger.
		each = $" ifTrue: [ out nextPutAll: '\"' ] ifFalse: [
			each = $\ ifTrue: [ out nextPutAll: '\\' ] ifFalse: [
				code < 32
					ifTrue: [ out nextPutAll: '\u00'; nextPutAll: (#('0' '1') at: code // 16 + 1); nextPut: ('0123456789abcdef' at: code \\ 16 + 1) ]
					ifFalse: [ out nextPut: each ] ] ] ].
	out nextPut: $".
	^ out contents
]

{ #category : #values }
TesseraHistoryWriter >> structure: aStructure [
	"An R2 structure as the format writes its value."
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first = 7 ] ]) ifTrue: [
		^ self object: { 'ref' -> (TesseraTce hexOf: (aStructure at: 3)). 'timeline' -> (aStructure at: 2) } ].
	^ self value: (TesseraValues valueOf: aStructure)
]

{ #category : #values }
TesseraHistoryWriter >> value: aValue [
	"A ManyTalk value as the format writes it."
	aValue isNil ifTrue: [ ^ TesseraJsonText text: 'null' ].
	(aValue == true or: [ aValue == false ]) ifTrue: [ ^ TesseraJsonText text: aValue printString ].
	aValue isInteger ifTrue: [
		^ aValue abs < (1 bitShift: 53)
			ifTrue: [ TesseraJsonText text: aValue printString ]
			ifFalse: [ self object: { 'int' -> aValue printString } ] ].
	aValue isSymbol ifTrue: [ ^ self object: { 'sym' -> aValue asString } ].
	aValue isString ifTrue: [ ^ TesseraJsonText text: (self string: aValue) ].
	aValue class == ByteArray ifTrue: [ ^ self object: { 'hex' -> (TesseraTce hexOf: aValue) } ].
	aValue isArray ifTrue: [ ^ self array: (aValue collect: [ :each | self value: each ]) ].
	(aValue isKindOf: TesseraQualifiedReference) ifTrue: [ ^ self object: { 'ref' -> (TesseraTce hexOf: aValue oid). 'timeline' -> aValue timeline } ].
	((aValue isKindOf: RemoteObject) and: [ aValue isRemote ]) ifTrue: [ ^ self object: { 'ref' -> (TesseraTce hexOf: aValue oid). 'timeline' -> aValue timeline } ].
	^ TesseraJsonText text: (self string: aValue printString)
]

{ #category : #initialization }
TesseraHistoryWriter >> version: anInteger [
	"Write the format's version anInteger, 1 to 13 (version 2 TM4's slice 4g, version 3 TM5's slice 5a4, version 4 TM5's follow-up slice 5j, version 5 slice 5q, version 6 slice tessera-checker-gaps: the authority's further reservations as events; version 7 TM6's slice 6c: the closure of a certified range, closeRange; version 8 TM6's slice 6d: the compaction of a run to a retired range, compactRange; version 9 TM6's slice 6h: the outbox's control transitions and the calls to the test journal and recipient; version 10 TM6's slice 6j: stock-1's sellOneFor:andOneFor:, two effects in one request, which the writer writes as any request; version 11 TM6's slice 6m: the test's forget of an effect at the journal, a journal event of its own (dispatchPairs:), and an item's UnresolvedDelivery from Registered, which the writer writes as any outbox change; version 12 TM6's slice 6o: the attempt and the time of sending of a call to the recipient (dispatchPairs:), and shop-2's countOf:, enqueueMany: and keepItems:, which the writer writes as any request)."
	(anInteger isInteger and: [ anInteger between: 1 and: 13 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'no history format version ' , anInteger printString ].
	version := anInteger
]

{ #category : #records }
TesseraHistoryWriter >> recordOfVersion2: aPayload [
	"Version 2's records of the entries version 1 did not know (record:). A retired key is named by its digest, H of its KEY's canonical bytes, as the RET names it, and by the key itself where a completion of the log holds it. A range's closure (RSC, 78; TM6's slice 6a) is written from version 7 as closeRange with its range [low, high], whatever its size (TM6's slice 6c); in versions 2 to 6 one of one session, which a certification of that session commits, is written as that session's close, the record they know, and one of more sessions has no record. A compaction of a run to a retired range (SRR, 92; TM6's slice 6d) is written from version 8 as compactRange with its range and its admitted sessions; in versions 2 to 7 one whose range is one session is written as that session's compact, with the disposition its admitted sessions give, and one of a larger range has no record. An outbox control transition (OBC, 93; TM6's slice 6h) is written from version 9, its changes each { effectId. state. attempt }; earlier versions have no record of it."
	| code |
	code := aPayload first.
	code = 70 ifTrue: [ ^ self object: { 'committed' -> (aPayload at: 3). 'reading' -> (aPayload at: 4) } ].
	code = 72 ifTrue: [ ^ self object: { 'control' -> 'cut' } ].
	code = 73 ifTrue: [ ^ self object: { 'control' -> 'inclusion'. 'cut' -> (aPayload at: 3). 'holders' -> (self value: (aPayload at: 5) asArray). 'committed' -> (aPayload at: 6). 'reading' -> (aPayload at: 7) } ].
	code = 74 ifTrue: [
		^ self object: { 'keys' -> (self array: ((aPayload at: 4) collect: [ :each | | known |
			known := keysByDigest at: each first ifAbsent: [ nil ].
			self object: ({ 'keyDigest' -> (TesseraTce hexOf: each first) } ,
				(known isNil ifTrue: [ #() ] ifFalse: [ { 'key' -> (self key: known) } ]) ,
				{ 'disposition' -> (each last = 1 ifTrue: [ 'wasCommitted' ] ifFalse: [ 'wasRejected' ]) }) ])) } ].
	code = 75 ifTrue: [ ^ self object: { 'control' -> 'close'. 'session' -> (aPayload at: 3) } ].
	code = 76 ifTrue: [ ^ self object: { 'control' -> 'compact'. 'session' -> (aPayload at: 3). 'disposition' -> ((aPayload at: 4) = 2 ifTrue: [ 'hadAdmissions' ] ifFalse: [ 'noAdmissions' ]) } ].
	(code = 78 and: [ version >= 7 ]) ifTrue: [ ^ self object: { 'control' -> 'closeRange'. 'range' -> (self value: { aPayload at: 3. aPayload at: 4 }) } ].
	(code = 78 and: [ (aPayload at: 3) = (aPayload at: 4) ]) ifTrue: [ ^ self object: { 'control' -> 'close'. 'session' -> (aPayload at: 3) } ].
	code = 79 ifTrue: [ ^ self object: { 'kind' -> ((aPayload at: 3) = 1 ifTrue: [ 'oids' ] ifFalse: [ 'effectIds' ]). 'number' -> (aPayload at: 5). 'range' -> (self value: { aPayload at: 6. aPayload at: 7 }) } ].
	(code = 92 and: [ version >= 8 ]) ifTrue: [
		^ self object: { 'control' -> 'compactRange'. 'range' -> (self value: { aPayload at: 3. aPayload at: 4 }). 'admitted' -> (self value: (aPayload at: 5) asArray) } ].
	(code = 92 and: [ (aPayload at: 3) = (aPayload at: 4) ]) ifTrue: [
		^ self object: { 'control' -> 'compact'. 'session' -> (aPayload at: 3). 'disposition' -> (((aPayload at: 5) includes: (aPayload at: 3)) ifTrue: [ 'hadAdmissions' ] ifFalse: [ 'noAdmissions' ]) } ].
	(code = 93 and: [ version >= 9 ]) ifTrue: [
		^ self object: { 'changes' -> (self array: ((aPayload at: 3) collect: [ :each |
			self object: {
				'effectId' -> (TesseraTce hexOf: each first).
				'state' -> (#('registered' 'dispatching' 'resolved' 'unresolvedDelivery' 'compacted') at: (each at: 2)).
				'attempt' -> (each at: 3) } ]) asArray) } ].
	version >= 13 ifTrue: [ ^ self recordOfVersion13: aPayload ].
	^ TesseraEncodingError new signal: 'no record of the history format for code ' , code printString
]

{ #category : #writing }
TesseraHistoryWriter >> operationsOf: aRootClassName [
	"{ name. initial state } of the operation specification (tessera/docs/history-format.md) that a home rooted in aRootClassName runs: stock-1 for TESSERA §1.2's stock (count 0); for the shop of the simulated cases (TesseraShopFixture, no items) shop-2 from version 2 (TM5's follow-up slice 5j: shop-1's operations and the staging cases' shelves, with the same results for shop-1's), shop-1 in version 1. Another root has none the checker knows: its name, so that the checker says so rather than recomputing another specification's results."
	aRootClassName = #TesseraStock ifTrue: [ ^ { 'stock-1'. self object: { 'count' -> 0 } } ].
	aRootClassName = #TesseraShopFixture ifTrue: [ ^ { version >= 2 ifTrue: [ 'shop-2' ] ifFalse: [ 'shop-1' ]. self object: { 'items' -> (self object: #()) } } ].
	^ { 'root:' , aRootClassName asString. self object: #() }
]

{ #category : #records }
TesseraHistoryWriter >> declared: someDeclarations [
	"Edition 18's declared dependencies (BIND's and QUERY's last element, §1.2 rule 2), [kind, reference] each — kind 1 a read, 2 a test; the reference a live one [7, timeline, oid] or, for a read, a version reference [8, timeline, oid, homeRevision] —, as version 3 writes them: { mode. ref. timeline } each, with revision for a version reference."
	^ self array: (someDeclarations collect: [ :each | | reference pairs |
		reference := each at: 2.
		pairs := OrderedCollection new.
		pairs add: 'mode' -> (each first = 1 ifTrue: [ 'read' ] ifFalse: [ 'test' ]).
		pairs add: 'ref' -> (TesseraTce hexOf: (reference at: 3)).
		pairs add: 'timeline' -> (reference at: 2).
		reference first = 8 ifTrue: [ pairs add: 'revision' -> (reference at: 4) ].
		self object: pairs asArray ])
]

{ #category : #records }
TesseraHistoryWriter >> queryBinding: aQuery [
	"QUERY [12, receiver, operation, arguments, declared] written as a binding is (binding:), with no preconditions."
	^ self binding: { 11. aQuery at: 2. aQuery at: 3. aQuery at: 4. #(). aQuery size >= 5 ifTrue: [ aQuery at: 5 ] ifFalse: [ #() ] }
]

{ #category : #writing }
TesseraHistoryWriter >> linesFor: aHistory log: aLog entries: someEntries configurations: someConfigurations voters: aCount [
	"The history's lines: the header; the invocations, replies, drops and faults in the order of their time (and of their record at one time; timedPairsFor:log:); then the committed entries. someConfigurations are the group's homes in the order they opened, the first at least. Versions 1 and 2 write one home, the first: the header names the operation specification of its root and its initial state (operationsOf:), and version 2's adds its first reservations and the retirement intervals to the profile (profileOf:). Version 3 (TM5's slice 5a4) writes every home in homes, each with its operation specification, initial state and first reservations; the rest of the profile, the first home's, holds for all. Versions 4 and 5 write the group as group 1 (linesFor:log:groups:), which means in version 4 what version 3 means; version 5 (slice 5q) is written so for every shape, one home included."
	| first header |
	version >= 4 ifTrue: [ ^ self linesFor: aHistory log: aLog groups: { { 1. aCount. someConfigurations. someEntries } } ].
	first := someConfigurations first.
	header := version >= 3
		ifTrue: [ {
			'format' -> 'tessera-history'. 'version' -> version.
			'timeline' -> first timeline. 'voters' -> aCount. 'maxBatch' -> 1.
			'profile' -> (self profileOf: first).
			'homes' -> (self array: (someConfigurations collect: [ :each | self homeOf: each ])) } ]
		ifFalse: [ | operations |
			operations := self operationsOf: first rootClass.
			{ 'format' -> 'tessera-history'. 'version' -> version. 'operations' -> operations first.
			'timeline' -> first timeline. 'home' -> first home.
			'initial' -> operations last. 'voters' -> aCount. 'maxBatch' -> 1.
			'profile' -> (self profileOf: first) } ].
	^ self lines: header timed: (self timedPairsFor: aHistory log: aLog) entries: (someEntries asArray collect: [ :each | self entry: each ])
]

{ #category : #writing }
TesseraHistoryWriter >> homeOf: aConfiguration [
	"A home of version 3's header: its ID, the operation specification its root runs and that specification's starting state (operationsOf:), and its first reservations."
	| operations |
	operations := self operationsOf: aConfiguration rootClass.
	^ self object: {
		'home' -> aConfiguration home.
		'operations' -> operations first.
		'initial' -> operations last.
		'oids' -> (self value: { aConfiguration lowSerial. aConfiguration highSerial }).
		'effectIds' -> (self value: { aConfiguration lowEffect. aConfiguration highEffect }) }
]

{ #category : #writing }
TesseraHistoryWriter >> timedPairsFor: aHistory log: aLog [
	"The invocations, replies, drops and faults of a run as { time. order. pairs } each, in the order of their simulated time and, at one time, of their record (eventPairs:, faultPairs:): the events of every version between the header and the entries. From version 6 the authority's further reservations too (reservationPairs:), and from version 9 the calls to the test journal and recipient (dispatchPairs:; TM6's slice 6h)."
	| timed |
	timed := OrderedCollection new.
	aHistory doWithIndex: [ :each :i | | pairs |
		pairs := self eventPairs: each.
		pairs ifNotNil: [ timed add: { each first. i. pairs } ] ].
	aLog doWithIndex: [ :each :i |
		(each at: 2) = #fault ifTrue: [ timed add: { each first. aHistory size + i. self faultPairs: each } ].
		((each at: 2) = #reservation and: [ version >= 6 ]) ifTrue: [ timed add: { each first. aHistory size + i. (lineage isNil ifTrue: [ #() asArray ] ifFalse: [ { 'group' -> lineage } ]) , (self reservationPairs: each) } ].
		((each at: 2) = #dispatch and: [ version >= 9 ]) ifTrue: [ timed add: { each first. aHistory size + i. self dispatchPairs: each } ] ].
	^ timed asArray sorted: [ :a :b | a first < b first or: [ a first = b first and: [ (a at: 2) <= (b at: 2) ] ] ]
]

{ #category : #writing }
TesseraHistoryWriter >> profileOf: aConfiguration [
	"The header's profile, from the configuration of the first home: its block and reserve sizes; in version 2 its first reservations, which version 3 and 4 give for each home (homeOf:); from version 2 the retirement intervals the run used; from version 9 its dispatch, none or nonProduction, and with nonProduction the run's recipient (TM6's slice 6h)."
	| var profile |
	profile := { 'blockSerials' -> aConfiguration blockSerials. 'blockEffects' -> aConfiguration blockEffects. 'reserveSerials' -> aConfiguration reserveSerials. 'reserveEffects' -> aConfiguration reserveEffects }.
	version = 2 ifTrue: [
		profile := profile , {
			'oids' -> (self value: { aConfiguration lowSerial. aConfiguration highSerial }).
			'effectIds' -> (self value: { aConfiguration lowEffect. aConfiguration highEffect }) } ].
	version >= 2 ifTrue: [
		profile := profile , {
			'retireMicros' -> aConfiguration retireAfter.
			'inclusionLagMicros' -> aConfiguration inclusionLag } ].
	version >= 9 ifTrue: [
		profile := profile , { 'dispatch' -> aConfiguration dispatchMode asString }.
		(aConfiguration dispatchesItems and: [ recipient notNil ]) ifTrue: [ profile := profile , { 'recipient' -> recipient asString } ] ].
	^ self object: profile
]

{ #category : #writing }
TesseraHistoryWriter >> lines: aHeader timed: someTimed entries: someEntries [
	"The history's lines, one JSON object each: the header aHeader (its pairs), the timed events (timedPairsFor:log:) with their time, then the entries (their pairs, entry: or entry:group:), seq numbering the events from 1."
	| var seq lines |
	lines := OrderedCollection new.
	lines add: (self object: aHeader) text.
	seq := 0.
	someTimed do: [ :each |
		seq := seq + 1.
		lines add: (self object: { 'seq' -> seq. 'time' -> each first } , (each at: 3)) text ].
	someEntries do: [ :each |
		seq := seq + 1.
		lines add: (self object: { 'seq' -> seq } , each) text ].
	^ lines asArray
]

{ #category : #records }
TesseraHistoryWriter >> entry: anEntry group: aGroupNumber [
	"A committed entry of group aGroupNumber as entry: writes it, naming its group (the format's version 4, TM5's follow-up slice 5j): its index and term are that group's."
	^ { 'group' -> aGroupNumber } , (self entry: anEntry)
]

{ #category : #writing }
TesseraHistoryWriter >> linesFor: aHistory log: aLog groups: someGroups [
	"The history's lines in the format's version 4 (TM5's follow-up slice 5j: several groups, T50) or 5 (slice 5q: the same layout, every shape), the version I was told: the header lists every group as { group. voters. homes }, its homes as version 3's (homeOf:), and holds no homes and no voters of its own; then the timed events as in every version; then each group's committed entries in the order of its indexes, each naming its group (entry:group:). someGroups are { group number. voter count. configurations of its homes in the order they opened. committed entries } each, in the order of the groups' numbers; the profile is the first group's first home's, and holds for every group."
	| first header entries |
	first := (someGroups first at: 3) first.
	header := {
		'format' -> 'tessera-history'. 'version' -> version.
		'timeline' -> first timeline. 'maxBatch' -> 1.
		'profile' -> (self profileOf: first).
		'groups' -> (self array: (someGroups collect: [ :each | self object: {
			'group' -> each first.
			'voters' -> (each at: 2).
			'homes' -> (self array: ((each at: 3) collect: [ :home | self homeOf: home ])) } ])) }.
	entries := OrderedCollection new.
	someGroups do: [ :each | (each at: 4) do: [ :entry | entries add: (self entry: entry group: each first) ] ].
	^ self lines: header timed: (self timedPairsFor: aHistory log: aLog) entries: entries asArray
]

{ #category : #records }
TesseraHistoryWriter >> dependencies: somePairs [
	"A completion's dependency set as the format's version 5 writes it (slice 5q; TESSERA v1.6 §1.3 L582, §2.1 L923): somePairs are the TRN's expected versions, { oid. C(TCE(OBJ)) } each in the order of their OIDs, written as { oid. version } in hex, in that order."
	^ self array: (somePairs collect: [ :pair | self object: { 'oid' -> (TesseraTce hexOf: pair first). 'version' -> (TesseraTce hexOf: (pair at: 2)) } ])
]

{ #category : #records }
TesseraHistoryWriter >> detail: aDetail [
	"A rejection's or a query failure's detail as the format writes it: a value (structure:), or, for the reasons whose detail is a list of its elements — 5 [qualified reference, homeId], 10 and 11 [qualified reference, homeId, position] (edition 18 R7) —, an array of them, each written as a value is. Until slice 5q such a detail was refused, in every version, so that no history of a run with one could be written."
	(aDetail isArray and: [ aDetail notEmpty and: [ aDetail first isArray ] ]) ifTrue: [ ^ self array: (aDetail collect: [ :each | self structure: each ]) ].
	^ self structure: aDetail
]

{ #category : #writing }
TesseraHistoryWriter >> reservationPairs: aLogLine [
	"{ time. #reservation. home. kind. number. low. high } (TesseraWorld noteReservation:): the pairs of a reservation event, the format's version 6."
	^ { 'kind' -> 'reservation'. 'home' -> (aLogLine at: 3). 'what' -> (aLogLine at: 4) asString. 'number' -> (aLogLine at: 5). 'range' -> (self value: { aLogLine at: 6. aLogLine at: 7 }) }
]

{ #category : #records }
TesseraHistoryWriter >> isCertification: someBytes of: aSession [
	"Whether a close's statement is the identity authority's certification that aSession is closed there, the history's certified (history-format.md): one of type 2, or one of type 3 naming a range [low, high] that holds aSession (§1.5 L832: a certification of one session is a range of one; TM6's slice 6a; until slice 6d only type 2 was written so). Read as structure: the writer verifies nothing, the home does."
	| statement |
	someBytes ifNil: [ ^ false ].
	statement := [ TesseraStatement fromSigned: someBytes ] on: Error do: [ :e | e return: nil ].
	statement ifNil: [ ^ false ].
	statement statementType = 2 ifTrue: [ ^ true ].
	^ statement statementType = 3 and: [ statement body size = 2 and: [ aSession between: statement body first and: statement body last ] ]
]

{ #category : #initialization }
TesseraHistoryWriter >> recipient: aMode [
	"The mode of the run's test recipient, #idempotent, #nonIdempotent or #seenBeforeCreate, or nil where the run has none (version 9's profile; TM6's slice 6h)."
	recipient := aMode
]

{ #category : #writing }
TesseraHistoryWriter >> dispatchPairs: aLogLine [
	"{ time. #dispatch. home. target. operation. arguments. answer } (TesseraWorldDispatch; TM6's slice 6h): the pairs of a journal or recipient event, the format's version 9; the test's forget of an effect at the journal (op forget, no home) from version 11 (TM6's slice 6m); a call to the recipient with the attempt it was sent under and the time it was sent, its fourth and fifth arguments, and the test's resolution of an effect with what it rests on, its third argument (finding, ordered or notOrdered; §6.4.2 L1651), from version 12 (TM6's slice 6o). A fault answer (unavailable, lost, ambiguous) is written alone, without the answer's other fields."
	| home target operation arguments answer what fault pairs |
	home := aLogLine at: 3.
	target := aLogLine at: 4.
	operation := aLogLine at: 5.
	arguments := aLogLine at: 6.
	answer := aLogLine at: 7.
	what := answer first.
	fault := #(#unavailable #lost #ambiguous) includes: what.
	target = #recipient ifTrue: [
		^ { 'kind' -> 'recipient'. 'home' -> home.
			'op' -> (recipient = #nonIdempotent ifTrue: [ 'create' ] ifFalse: [ 'createIfAbsent' ]).
			'effectId' -> (TesseraTce hexOf: arguments first).
			'order' -> (self value: (arguments at: 3) asArray).
			'answer' -> what asString } ,
			(version >= 12 ifTrue: [ { 'attempt' -> (arguments at: 4). 'sent' -> (arguments at: 5) } ] ifFalse: [ #() ]) ].
	pairs := home isNil ifTrue: [ { 'kind' -> 'journal' } ] ifFalse: [ { 'kind' -> 'journal'. 'home' -> home } ].
	operation = #register: ifTrue: [ | registration |
		registration := TesseraTce decode: arguments first.
		^ pairs , { 'op' -> 'register'. 'key' -> (self key: (registration at: 2)).
			'effectIds' -> (self array: ((registration at: 6) collect: [ :each | TesseraTce hexOf: (each at: 2) ]) asArray).
			'answer' -> what asString } ].
	operation = #authorize: ifTrue: [
		^ pairs , { 'op' -> 'authorize'. 'effectId' -> (TesseraTce hexOf: arguments first). 'answer' -> what asString } ,
			(what = #authorized ifTrue: [ { 'attempt' -> answer last } ] ifFalse: [ #() ]) ].
	operation = #report:attempt:outcome:evidence: ifTrue: [
		^ pairs , { 'op' -> 'report'. 'effectId' -> (TesseraTce hexOf: arguments first). 'attempt' -> (arguments at: 2). 'outcome' -> (arguments at: 3) asString. 'answer' -> what asString } ].
	operation = #acknowledge: ifTrue: [
		^ pairs , { 'op' -> 'acknowledge'. 'effectId' -> (TesseraTce hexOf: arguments first). 'answer' -> what asString } ].
	operation = #lookup: ifTrue: [
		^ pairs , { 'op' -> 'lookup'. 'effectId' -> (TesseraTce hexOf: arguments first). 'answer' -> what asString } ,
			((fault not and: [ answer size >= 2 ]) ifTrue: [ { 'attempt' -> (answer at: 2) } ] ifFalse: [ #() ]) ].
	operation = #reconcile ifTrue: [ | resolves |
		resolves := (arguments at: 2) = #resolve.
		^ pairs , { 'op' -> 'reconcile'. 'effectId' -> (TesseraTce hexOf: arguments first).
			'resolution' -> (resolves ifTrue: [ 'resolve' ] ifFalse: [ 'another' ]) } ,
			((resolves and: [ version >= 12 ]) ifTrue: [ { 'finding' -> (arguments at: 3) asString } ] ifFalse: [ #() ]) ,
			{ 'answer' -> what asString } ].
	operation = #forget ifTrue: [
		^ pairs , { 'op' -> 'forget'. 'effectId' -> (TesseraTce hexOf: arguments first). 'answer' -> what asString } ].
	^ pairs , { 'op' -> operation asString. 'answer' -> what asString }
]

{ #category : #lineages }
TesseraHistoryWriter >> linesFor: someParts acts: someActs [
	"The history of a deployment that was restored, once or more often, in the format's version 13 (TM9). someParts, a lineage's group each, in the order of the lineages: { lineage, which is its group's number too. what its callers sent and received (TesseraWorld history). its log. its committed entries. the configurations of its homes. voter count. nil, or where it began: { group. { index. term }. the homes that stood there } }. someActs are the identity authority's, { time. #fenced. lineage. S_fence. the next lineage } and { time. #inService. lineage }. All of them run on one clock; the events are in its order, one lineage's before the next one's at one time."
	| timed entries seen |
	version := 13.
	timed := OrderedCollection new.
	someActs do: [ :each | timed add: { each first. 0. timed size. self actPairs: each } ].
	entries := OrderedCollection new.
	seen := Dictionary new.
	someParts do: [ :part |
		lineage := part first.
		(self timedPairsFor: (part at: 2) log: (part at: 3)) do: [ :each | timed add: { each first. lineage. each at: 2. each last } ].
		revisions := self revisionsWhere: (part at: 7) began: seen.
		seen at: lineage put: { part at: 7. OrderedCollection new }.
		(part at: 4) do: [ :entry |
			entries add: (self entry: entry group: lineage).
			(seen at: lineage) last add: { entry index. entry home. revisions at: entry home } ] ].
	^ self
		lines: {
			'format' -> 'tessera-history'. 'version' -> 13.
			'timeline' -> (someParts first at: 5) first timeline. 'maxBatch' -> 1.
			'profile' -> (self profileOf: (someParts first at: 5) first).
			'groups' -> (self array: (someParts collect: [ :each | self groupOf: each ])) }
		timed: ((timed asArray sorted: [ :a :b | self is: a before: b ]) collect: [ :each | { each first. nil. each last } ])
		entries: entries asArray
]

{ #category : #lineages }
TesseraHistoryWriter >> is: aTimed before: another [
	"By time, then lineage, then the order in which each was recorded."
	(1 to: 3) do: [ :i | (aTimed at: i) = (another at: i) ifFalse: [ ^ (aTimed at: i) < (another at: i) ] ].
	^ true
]

{ #category : #lineages }
TesseraHistoryWriter >> revisionsWhere: anOriginOrNil began: seenByGroup [
	"The revision of every home in the group and at the position that anOriginOrNil names (linesFor:acts:), from what I wrote of that group, and where it had written none by then, of the one that it began from."
	| found origin |
	found := Dictionary new.
	anOriginOrNil isNil ifTrue: [ ^ found ].
	origin := seenByGroup at: anOriginOrNil first.
	(self revisionsWhere: origin first began: seenByGroup) keysAndValuesDo: [ :home :revision | found at: home put: revision ].
	origin last do: [ :each | each first <= (anOriginOrNil at: 2) first ifTrue: [ found at: (each at: 2) put: each last ] ].
	^ found
]

{ #category : #lineages }
TesseraHistoryWriter >> groupOf: aPart [
	"A group of version 13's header."
	| origin |
	origin := aPart at: 7.
	^ self object: {
		'group' -> aPart first.
		'lineage' -> aPart first.
		'voters' -> (aPart at: 6).
		'homes' -> (self array: ((aPart at: 5) collect: [ :each | | operations |
			operations := self operationsOf: each rootClass.
			self object: {
				'home' -> each home.
				'operations' -> operations first.
				'initial' -> ((origin notNil and: [ origin last includes: each home ]) ifTrue: [ nil ] ifFalse: [ operations last ]).
				'oids' -> (self value: { each lowSerial. each highSerial }).
				'effectIds' -> (self value: { each lowEffect. each highEffect }) } ])).
		'from' -> (origin ifNotNil: [ self object: { 'group' -> origin first. 'position' -> (self value: (origin at: 2) asArray) } ]) }
]

{ #category : #lineages }
TesseraHistoryWriter >> actPairs: anAct [
	(anAct at: 2) = #inService ifTrue: [ ^ { 'kind' -> 'lineage'. 'act' -> 'inService'. 'lineage' -> (anAct at: 3) } ].
	^ { 'kind' -> 'lineage'. 'act' -> 'fenced'. 'lineage' -> (anAct at: 3). 'session' -> (anAct at: 4). 'by' -> (anAct at: 5) }
]

{ #category : #lineages }
TesseraHistoryWriter >> lineagePairs [
	^ lineage isNil ifTrue: [ #() asArray ] ifFalse: [ { 'lineage' -> lineage } ]
]

{ #category : #lineages }
TesseraHistoryWriter >> connection: anEvent [
	"The delivery's number, one of its own across the lineages: every world counts from 1."
	^ lineage isNil ifTrue: [ anEvent at: 3 ] ifFalse: [ lineage - 1 * 1000000 + (anEvent at: 3) ]
]

{ #category : #lineages }
TesseraHistoryWriter >> lineagesOf: aResponse [
	"What stands beside an answer from a restored home."
	(version < 13 or: [ aResponse lineages isNil ]) ifTrue: [ ^ #() asArray ].
	^ { 'lineages' -> (self value: aResponse lineages asArray). 'late' -> (aResponse late ifNotNil: [ :bytes | self value: bytes ]) }
]

{ #category : #lineages }
TesseraHistoryWriter >> isRepeated: aPayload [
	"Whether the home committed this fence or this return to service already, which then changes nothing. Asked once for each entry."
	| seen key |
	(aPayload first = 106 or: [ aPayload first = 108 ]) ifFalse: [ ^ false ].
	seen := aPayload first = 106 ifTrue: [ fenced ] ifFalse: [ inService ].
	key := { aPayload at: 2. aPayload at: 3 } printString.
	(seen includes: key) ifTrue: [ ^ true ].
	seen add: key.
	^ false
]

{ #category : #lineages }
TesseraHistoryWriter >> recordOfVersion13: aPayload [
	"What a restored home commits of its lineage and of a reconciliation: SFN (106), RCN (107) of its four kinds, and BAS (108)."
	| code kind content |
	code := aPayload first.
	code = 106 ifTrue: [ ^ self object: { 'control' -> 'fence'. 'lineage' -> (aPayload at: 3). 'fences' -> (self value: ((aPayload at: 4) collect: [ :each | { each first. each last } ]) asArray). 'oids' -> (self value: (aPayload at: 5) asArray). 'effectIds' -> (self value: (aPayload at: 6) asArray). 'new' -> (aPayload at: 8) } ].
	code = 108 ifTrue: [ ^ self object: { 'control' -> 'inService'. 'lineage' -> (aPayload at: 3) } ].
	code = 107 ifFalse: [ ^ TesseraEncodingError new signal: 'no record of the history format for code ' , code printString ].
	kind := aPayload at: 4.
	content := aPayload at: 6.
	kind = 1 ifTrue: [ ^ self object: { 'control' -> 'notAdmitted'. 'issuer' -> (aPayload at: 5). 'session' -> content first. 'key' -> (self value: (content at: 2)) } ].
	kind = 2 ifTrue: [ ^ self object: { 'control' -> 'complete'. 'issuer' -> (aPayload at: 5). 'runs' -> (self value: (content collect: [ :each | each asArray ]) asArray) } ].
	kind = 4 ifTrue: [ ^ self object: { 'control' -> 'decided'. 'key' -> (self value: content) } ].
	keysByDigest at: (TesseraRecords digestOf: content first) put: content first.
	^ self object: {
		'control' -> 'late'.
		'issuer' -> (aPayload at: 5).
		'key' -> (self key: content first).
		'binding' -> (self value: (content at: 2)).
		'outcome' -> (self outcome: (TesseraTce decode: (content at: 3))).
		'receipt' -> (self value: (content at: 4)).
		'effects' -> (self array: ((content at: 5) collect: [ :each | TesseraTce hexOf: each first ])) }
]
