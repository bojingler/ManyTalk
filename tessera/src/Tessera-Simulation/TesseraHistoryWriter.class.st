"I write a simulated run as a history in the format of tessera/docs/history-format.md, the only interface to the checker written apart from the implementation (TESSERA §7.1, §7.2, §7.8; the branch's decision T27): a header, then the callers' invocations and the replies they received, the replies and deliveries dropped, the faults injected — in the order of their simulated time, numbered by seq —, then the committed log's entries, each record decoded. linesFor:log:entries:configurations:voters: answers the lines, one JSON object each, for the group's homes in the order they opened (linesFor:log:entries:configuration:voters: for one). Values are written as the format says: Integers as numbers ({""int"": …} past 2^53), Strings as strings, Symbols as {""sym"": …}, ByteArrays as {""hex"": …}, Arrays as arrays, live references as {""ref"": oid hex, ""timeline"": …}. I write the format's version 2 (TM4's slice 4g), unless told version: 1 or 3. Version 1 is the version the checker read before version 2. Version 2 adds the home's first reservations and the retirement intervals to the header, the responses closedSession, retiredRequest and sessionRetired, and the records of retirement (each key mapped back from the digest the RET names to the key of the completion it retires, keysByDigest), session control, ticks, checkpoint control and further ranges. Version 3 (TM5's slice 5a4) writes several homes of one group: the header lists the homes, each with its operation specification, initial state and first reservations (homeOf:); each invocation names its home, the event's seventh element; a binding and a query carry their declared dependencies (declared:); and a home's creation is a placementControl entry, homeCreate (§2.1), where versions 1 and 2 write an installation. Versions 1 and 2 write the first home alone. Revisions are counted per home (revisions), OIDs published across homes (published: an OID names its home)."
Class {
	#name : #TesseraHistoryWriter,
	#superclass : #IdentityObject,
	#instVars : [ 'published', 'revisions', 'version', 'keysByDigest' ],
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
	"A committed entry and its record decoded. A home's creation (its record of code 65) is written as type installation in versions 1 and 2, and as placementControl in version 3 (§2.1: HomeCreate is a PlacementControl transition), whatever type an older log gave it."
	| payload revision type |
	payload := TesseraTce decode: anEntry payload.
	revision := (revisions at: anEntry home ifAbsent: [ 0 ]) + 1.
	revisions at: anEntry home put: revision.
	type := payload first = 65
		ifTrue: [ version >= 3 ifTrue: [ 'placementControl' ] ifFalse: [ 'installation' ] ]
		ifFalse: [ anEntry type asString ].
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
		^ pairs , { 'home' -> (anEvent at: 7) } ].
	kind = #reply ifTrue: [
		(anEvent at: 4) class == TesseraResponse ifFalse: [ ^ nil ].
		^ { 'kind' -> 'reply'. 'connection' -> (anEvent at: 3). 'attempt' -> ('d' , (anEvent at: 3) printString). 'response' -> (self response: (anEvent at: 4)) } ].
	kind = #dropped ifTrue: [ ^ { 'kind' -> 'dropped'. 'connection' -> (anEvent at: 3). 'attempt' -> ('d' , (anEvent at: 3) printString). 'what' -> 'reply' } ].
	kind = #undelivered ifTrue: [ ^ { 'kind' -> 'dropped'. 'connection' -> (anEvent at: 3). 'attempt' -> ('d' , (anEvent at: 3) printString). 'what' -> 'delivery' } ].
	^ nil
]

{ #category : #writing }
TesseraHistoryWriter >> faultPairs: aLogLine [
	"{ time. #fault. what. ... }: a fault, for the reader."
	| what |
	what := aLogLine at: 3.
	^ { 'kind' -> 'fault'. 'what' -> what asString. 'node' -> ((aLogLine size >= 4 and: [ (aLogLine at: 4) isInteger ]) ifTrue: [ aLogLine at: 4 ] ifFalse: [ nil ]). 'detail' -> (aLogLine copyFrom: 3 to: aLogLine size) printString }
]

{ #category : #records }
TesseraHistoryWriter >> invocation: anEvent [
	"{ time. #invoke. delivery. node. operation. request. home }: the pairs of an invoke event; nil for the opening of the home, which no caller sends. A request to close a session is written as op close with its session, its requester (authority for the authority's certification relayed) and whether it carries the certification; the checker's format takes it with its version 2 (TM4's slice 4g). A query's binding carries the QUERY's declared dependencies, which version 3 writes (binding:)."
	| request op |
	(anEvent at: 5) = #open ifTrue: [ ^ nil ].
	request := anEvent at: 6.
	op := anEvent at: 5.
	op = #closeSession: ifTrue: [
		^ { 'kind' -> 'invoke'.
			'caller' -> (request requester ifNil: [ 'authority' ] ifNotNil: [ :bytes | bytes asString ]).
			'connection' -> (anEvent at: 3).
			'attempt' -> ('d' , (anEvent at: 3) printString).
			'op' -> 'close'.
			'node' -> (anEvent at: 4).
			'session' -> request session.
			'certified' -> (request statement notNil and: [ ([ (TesseraStatement fromSigned: request statement) statementType ] on: Error do: [ :e | e return: nil ]) = 2 ]) } ].
	op = #readStale: ifTrue: [ | query |
		query := TesseraTce decode: request first.
		^ { 'kind' -> 'invoke'. 'caller' -> 'query'. 'connection' -> (anEvent at: 3). 'attempt' -> ('d' , (anEvent at: 3) printString). 'op' -> 'readStale'. 'node' -> (anEvent at: 4). 'query' -> (self queryBinding: query). 'minimum' -> (request last ifNotNil: [ :position | self object: { 'lineage' -> position first. 'timeline' -> (position at: 2). 'revision' -> (position at: 3) } ]) } ].
	op = #query: ifTrue: [ | query |
		query := TesseraTce decode: request.
		^ { 'kind' -> 'invoke'. 'caller' -> 'query'. 'connection' -> (anEvent at: 3). 'attempt' -> ('d' , (anEvent at: 3) printString). 'op' -> 'query'. 'node' -> (anEvent at: 4). 'query' -> (self queryBinding: query) } ].
	^ { 'kind' -> 'invoke'.
		'caller' -> ((TesseraTce decode: request key) at: 4) asString.
		'connection' -> (anEvent at: 3).
		'attempt' -> ('d' , (anEvent at: 3) printString).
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
	"RES [20, 1, 1, value] or REJ [21, reason, detail]."
	anOutcome first = 20 ifTrue: [ ^ self object: { 'kind' -> 'committed'. 'result' -> (self structure: (anOutcome at: 4)) } ].
	^ self object: { 'kind' -> 'rejected'. 'reason' -> (anOutcome at: 2). 'detail' -> (self structure: (anOutcome at: 3)) }
]

{ #category : #records }
TesseraHistoryWriter >> record: aPayload [
	"The record of a committed entry as the format writes it. Version 1: a SessionClose (SCL, 75) as { session } and a compaction (SRT, 76) as { session. disposition }, the shapes version 1's reader took, and a record the format does not know by its code. Version 2 (TM4's slice 4g): a retirement (RET, 74) as its keys, each mapped back from its digest to the key of the completion it retires, with its disposition; session control as { control: close | compact ... }; a tick (TCK, 70); checkpoint control (CPT 72, INC 73); a further range (RSV, 79). Version 3 (TM5's slice 5a4): the same, a home's creation (65) as { control: homeCreate. root. published }, and an observation of publication (OBP, 77; TM5's slice 5e1) as { observation: publication }, which records its revision alone, the entry's revision."
	| code |
	code := aPayload first.
	code = 69 ifTrue: [ ^ self object: #() ].
	code = 68 ifTrue: [ ^ self object: { 'term' -> (aPayload at: 3). 'serials' -> (self value: { aPayload at: 4. aPayload at: 5 }). 'effects' -> (self value: { aPayload at: 6. aPayload at: 7 }) } ].
	code = 65 ifTrue: [ | oids pairs |
		oids := (aPayload at: 4) collect: [ :each | TesseraObjectVersions oidOf: each ].
		published addAll: oids.
		pairs := { 'root' -> (TesseraTce hexOf: (aPayload at: 3)). 'published' -> (self array: (oids collect: [ :each | TesseraTce hexOf: each ])) }.
		^ self object: (version >= 3 ifTrue: [ { 'control' -> 'homeCreate' } , pairs ] ifFalse: [ pairs ]) ].
	code = 64 ifTrue: [ | oids fresh |
		keysByDigest at: (TesseraRecords digestOf: (aPayload at: 2)) put: (aPayload at: 2).
		oids := ((aPayload at: 5) collect: [ :each | TesseraObjectVersions oidOf: each ]) asArray.
		fresh := oids reject: [ :each | published includes: each ].
		published addAll: oids.
		^ self object: {
			'key' -> (self key: (aPayload at: 2)).
			'binding' -> (self binding: (aPayload at: 3)).
			'outcome' -> (self outcome: (aPayload at: 4)).
			'published' -> (self array: (fresh collect: [ :each | TesseraTce hexOf: each ])).
			'changed' -> (self array: ((oids reject: [ :each | fresh includes: each ]) collect: [ :each | TesseraTce hexOf: each ])).
			'effects' -> (self array: ((aPayload at: 6) collect: [ :each | self object: { 'ordinal' -> each first. 'effectId' -> (TesseraTce hexOf: (each at: 2)). 'instruction' -> (self structure: (each at: 3)) } ])) } ].
	code = 66 ifTrue: [ | observation |
		observation := aPayload at: 2.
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
	"A response the caller received, as the format writes it; a retired request's and a retired session's disposition as the format names it, in both versions (version 1's reader takes them)."
	| kind |
	kind := aResponse kind.
	kind = #committed ifTrue: [ ^ self object: { 'kind' -> 'committed'. 'result' -> (self structure: (aResponse outcomeRecord at: 4)). 'revision' -> aResponse revision. 'receipt' -> (self value: aResponse receipt) } ].
	kind = #rejected ifTrue: [ ^ self object: { 'kind' -> 'rejected'. 'reason' -> aResponse reason. 'detail' -> (self structure: (aResponse outcomeRecord at: 3)). 'revision' -> aResponse revision. 'receipt' -> (self value: aResponse receipt) } ].
	kind = #unrecorded ifTrue: [ ^ self object: { 'kind' -> 'unrecorded'. 'revision' -> aResponse revision } ].
	kind = #redirect ifTrue: [ ^ self object: { 'kind' -> 'redirect'. 'leader' -> aResponse text } ].
	kind = #notAdmitted ifTrue: [ ^ self object: { 'kind' -> 'notAdmitted'. 'reason' -> aResponse text asString } ].
	kind = #read ifTrue: [ ^ self object: { 'kind' -> 'read'. 'result' -> (self structure: (aResponse outcomeRecord at: 4)). 'revision' -> aResponse revision } ].
	kind = #stale ifTrue: [ ^ self object: { 'kind' -> 'stale'. 'result' -> (self structure: (aResponse outcomeRecord at: 4)). 'revision' -> aResponse revision. 'timeline' -> aResponse timelineRead. 'lineage' -> aResponse lineageRead } ].
	kind = #queryFailed ifTrue: [ ^ self object: { 'kind' -> 'queryFailed'. 'reason' -> aResponse reason. 'detail' -> (self structure: (aResponse outcomeRecord at: 3)) } ].
	(kind = #retiredRequest or: [ kind = #sessionRetired ]) ifTrue: [
		^ self object: { 'kind' -> kind asString. 'disposition' -> (aResponse disposition ifNotNil: [ :disposition | (disposition asString copyFrom: 1 to: 1) asLowercase , (disposition asString copyFrom: 2 to: disposition size) ]) } ].
	^ self object: { 'kind' -> kind asString }
]

{ #category : #initialization }
TesseraHistoryWriter >> setUp [
	published := Set new.
	revisions := Dictionary new.
	version := 2.
	keysByDigest := Dictionary new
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
	"Write the format's version anInteger, 1 to 3 (version 2 TM4's slice 4g, version 3 TM5's slice 5a4)."
	(#(1 2 3) includes: anInteger) ifFalse: [ ^ TesseraEncodingError new signal: 'no history format version ' , anInteger printString ].
	version := anInteger
]

{ #category : #records }
TesseraHistoryWriter >> recordOfVersion2: aPayload [
	"Version 2's records of the entries version 1 did not know (record:). A retired key is named by its digest, H of its KEY's canonical bytes, as the RET names it, and by the key itself where a completion of the log holds it."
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
	code = 79 ifTrue: [ ^ self object: { 'kind' -> ((aPayload at: 3) = 1 ifTrue: [ 'oids' ] ifFalse: [ 'effectIds' ]). 'number' -> (aPayload at: 5). 'range' -> (self value: { aPayload at: 6. aPayload at: 7 }) } ].
	^ TesseraEncodingError new signal: 'no record of the history format for code ' , code printString
]

{ #category : #writing }
TesseraHistoryWriter >> operationsOf: aRootClassName [
	"{ name. initial state } of the operation specification (tessera/docs/history-format.md) that a home rooted in aRootClassName runs: stock-1 for TESSERA §1.2's stock (count 0), shop-1 for the shop of the simulated cases' receipts, coalescing, allocation and ranges (no items). Another root has none the checker knows: its name, so that the checker says so rather than recomputing another specification's results."
	aRootClassName = #TesseraStock ifTrue: [ ^ { 'stock-1'. self object: { 'count' -> 0 } } ].
	aRootClassName = #TesseraShopFixture ifTrue: [ ^ { 'shop-1'. self object: { 'items' -> (self object: #()) } } ].
	^ { 'root:' , aRootClassName asString. self object: #() }
]

{ #category : #records }
TesseraHistoryWriter >> declared: someDeclarations [
	"Edition 16's declared dependencies (BIND's and QUERY's last element, §1.2 rule 2), [kind, reference] each — kind 1 a read, 2 a test; the reference a live one [7, timeline, oid] or, for a read, a version reference [8, timeline, oid, homeRevision] —, as version 3 writes them: { mode. ref. timeline } each, with revision for a version reference."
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
	"The history's lines: the header; the invocations, replies, drops and faults in the order of their time (and of their record at one time); then the committed entries. someConfigurations are the group's homes in the order they opened, the first at least. Versions 1 and 2 write one home, the first: the header names the operation specification of its root and its initial state (operationsOf:), and version 2's adds its first reservations and the retirement intervals to the profile. Version 3 (TM5's slice 5a4) writes every home in homes, each with its operation specification, initial state and first reservations; the rest of the profile, the first home's, holds for all."
	| var timed var seq lines var profile first header |
	first := someConfigurations first.
	timed := OrderedCollection new.
	aHistory doWithIndex: [ :each :i | | pairs |
		pairs := self eventPairs: each.
		pairs ifNotNil: [ timed add: { each first. i. pairs } ] ].
	aLog doWithIndex: [ :each :i |
		(each at: 2) = #fault ifTrue: [ timed add: { each first. aHistory size + i. self faultPairs: each } ] ].
	timed := timed asArray sorted: [ :a :b | a first < b first or: [ a first = b first and: [ (a at: 2) <= (b at: 2) ] ] ].
	profile := { 'blockSerials' -> first blockSerials. 'blockEffects' -> first blockEffects. 'reserveSerials' -> first reserveSerials. 'reserveEffects' -> first reserveEffects }.
	version = 2 ifTrue: [
		profile := profile , {
			'oids' -> (self value: { first lowSerial. first highSerial }).
			'effectIds' -> (self value: { first lowEffect. first highEffect }) } ].
	version >= 2 ifTrue: [
		profile := profile , {
			'retireMicros' -> first retireAfter.
			'inclusionLagMicros' -> first inclusionLag } ].
	header := version >= 3
		ifTrue: [ {
			'format' -> 'tessera-history'. 'version' -> version.
			'timeline' -> first timeline. 'voters' -> aCount. 'maxBatch' -> 1.
			'profile' -> (self object: profile).
			'homes' -> (self array: (someConfigurations collect: [ :each | self homeOf: each ])) } ]
		ifFalse: [ | operations |
			operations := self operationsOf: first rootClass.
			{ 'format' -> 'tessera-history'. 'version' -> version. 'operations' -> operations first.
			'timeline' -> first timeline. 'home' -> first home.
			'initial' -> operations last. 'voters' -> aCount. 'maxBatch' -> 1.
			'profile' -> (self object: profile) } ].
	lines := OrderedCollection new.
	lines add: (self object: header) text.
	seq := 0.
	timed do: [ :each |
		seq := seq + 1.
		lines add: (self object: { 'seq' -> seq. 'time' -> each first } , (each at: 3)) text ].
	someEntries do: [ :each |
		seq := seq + 1.
		lines add: (self object: { 'seq' -> seq } , (self entry: each)) text ].
	^ lines asArray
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
