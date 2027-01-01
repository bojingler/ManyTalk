"I build the records of TESSERA edition 18, R6 to R8, as the structures TesseraTce encodes, class side only and pure: the request key (KEY, 10), the binding (BIND, 11) with its operation — a send [1, selector] or a block [2, block] — and its declared dependencies in ascending order of their references' canonical bytes, the strict query (QUERY, 12) and the preimage of its query key (SKEY, 13); the result (RES, 20), the recorded rejection (REJ, 21) with a constructor for each reason of R7, the receipt (RCPT, 22); the compared part of a completion (CMP, 30), the observation (OBS, 31) of a key's status or of a strict read, the self-contained outbox item (OBX, 32) and the journal registration (JREG, 33), with the transition identity they carry; and the transition charge of R5.5. A status observation's answers are R8's 0 to 7: the answer names the status alone, RetiredRequest's 4 whatever its disposition, which the key's retirement evidence gives (TESSERA v1.6 L923; slice 5o withdrew the port's own answers 8 and 9 of decision T40, which carried it). Arguments and results are ManyTalk values, mapped by TesseraValues. A binding that R6 calls malformed — declarations out of order or repeated, a declaration of another kind, a binding past the profile's binding bound — is refused with TesseraEncodingError, whether it is built or decoded (bindingFromBytes:). A retry matches its key's binding when the bytes are the same (R6), so records are compared by their bytes; the value classes of the requests' side are built over me."
Class {
	#name : #TesseraRecords,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Encoding'
}

{ #category : #rejections }
TesseraRecords class >> applicationFailure: aValue [
	^ self rejection: 1 detail: (TesseraValues structureOf: aValue)
]

{ #category : #bindings }
TesseraRecords class >> bindingFromBytes: aByteArray [
	"The binding whose bytes these are, or TesseraEncodingError for a malformed one (R6), such as one too deep for the records of its completion (levelsAroundOutcome)."
	aByteArray size > TesseraProfile bindingBound ifTrue: [ ^ self refuse: 'a binding past the binding bound' ].
	^ self checkBinding: (TesseraTce decode: aByteArray under: self levelsAroundOutcome)
]

{ #category : #bindings }
TesseraRecords class >> bindingReceiver: aReference operation: anOperation arguments: someArguments preconditions: someBlocks declared: someDeclared [
	"BIND (R6): [11, receiver, operation, arguments, preconditions, declared]; someDeclared as declared: answers it."
	^ self checkBinding: { 11.
		TesseraValues structureOf: aReference.
		anOperation.
		(someArguments collect: [ :each | TesseraValues structureOf: each ]) asArray.
		(someBlocks collect: [ :each | TesseraValues structureOf: each ]) asArray.
		someDeclared asArray }
]

{ #category : #bindings }
TesseraRecords class >> blockOperation: aBlockValue [
	"An evaluation of the block with the arguments (R6)."
	^ { 2. aBlockValue tesseraStructure }
]

{ #category : #charges }
TesseraRecords class >> chargeOfBinding: aBinding dependencies: aCount objects: someObjects outcome: anOutcome effects: someEffects [
	"The transition charge of R5.5: the binding, the dependency charge for each dependency, each object written or published, the outcome, and for each effect its key, the binding, its instruction and the effect charge; someEffects are [key, instruction]."
	| binding var total |
	binding := (self encode: aBinding) size.
	total := binding + (aCount * TesseraProfile dependencyCharge) + (self encode: anOutcome) size.
	1 to: someObjects size do: [ :i | total := total + (self encode: (someObjects at: i)) size ].
	1 to: someEffects size do: [ :i | | effect |
		effect := someEffects at: i.
		total := total + (self encode: effect first) size + binding + (self encode: (effect at: 2)) size + TesseraProfile effectCharge ].
	^ total
]

{ #category : #bindings }
TesseraRecords class >> checkBinding: aBinding [
	| operation |
	(aBinding isArray and: [ aBinding size = 6 and: [ aBinding first = 11 ] ]) ifFalse: [ ^ self refuse: 'not a binding' ].
	((aBinding at: 2) isArray and: [ (aBinding at: 2) notEmpty and: [ (aBinding at: 2) first = 7 ] ]) ifFalse: [ ^ self refuse: 'a receiver that is not a qualified reference' ].
	operation := aBinding at: 3.
	((operation isArray and: [ operation size = 2 ]) and: [
		(operation first = 1 and: [ (operation at: 2) class == ByteArray and: [ TesseraValues isText: (operation at: 2) ] ])
			or: [ operation first = 2 and: [ (operation at: 2) isArray and: [ (operation at: 2) size = 3 and: [ (operation at: 2) first = 9 ] ] ] ] ])
				ifFalse: [ ^ self refuse: 'an operation that is neither [1, selector] nor [2, block]' ].
	(aBinding at: 4) isArray ifFalse: [ ^ self refuse: 'arguments that are not an array' ].
	((aBinding at: 5) isArray and: [ (aBinding at: 5) allSatisfy: [ :each | each isArray and: [ each size = 3 and: [ each first = 9 ] ] ] ])
		ifFalse: [ ^ self refuse: 'preconditions that are not blocks' ].
	self checkDeclared: (aBinding at: 6).
	(self encode: aBinding) size > TesseraProfile bindingBound ifTrue: [ ^ self refuse: 'a binding past the binding bound' ].
	^ aBinding
]

{ #category : #checking }
TesseraRecords class >> checkBytes: aByteArray named: aName [
	aByteArray class == ByteArray ifFalse: [ ^ self refuse: aName , ' is a byte string' ].
	^ aByteArray
]

{ #category : #bindings }
TesseraRecords class >> checkDeclared: someDeclared [
	"Each [kind, reference], kind 1 or 2, the reference qualified (kind 7) or, read, a version reference (8); strictly ascending by the references' bytes, so none twice (R6)."
	| var previous |
	someDeclared isArray ifFalse: [ ^ self refuse: 'declared dependencies that are not an array' ].
	previous := nil.
	1 to: someDeclared size do: [ :i | | entry kind reference bytes |
		entry := someDeclared at: i.
		(entry isArray and: [ entry size = 2 ]) ifFalse: [ ^ self refuse: 'a declared dependency is [kind, reference]' ].
		kind := entry first.
		reference := entry at: 2.
		(kind = 1 or: [ kind = 2 ]) ifFalse: [ ^ self refuse: 'a declared dependency of kind ' , kind printString ].
		(reference isArray and: [ reference notEmpty and: [ reference first = 7 or: [ kind = 1 and: [ reference first = 8 ] ] ] ])
			ifFalse: [ ^ self refuse: 'a declared dependency that names no qualified reference' ].
		bytes := TesseraTce encode: reference.
		(previous notNil and: [ (self isBytes: previous before: bytes) not ])
			ifTrue: [ ^ self refuse: 'declared dependencies are not in ascending order, or repeat' ].
		previous := bytes ].
	^ someDeclared
]

{ #category : #checking }
TesseraRecords class >> checkUnsigned: anInteger named: aName [
	(anInteger isInteger and: [ anInteger >= 0 and: [ anInteger < (1 bitShift: 64) ] ])
		ifFalse: [ ^ self refuse: aName , ' is an unsigned Integer below 2^64' ].
	^ anInteger
]

{ #category : #records }
TesseraRecords class >> completionKey: aKey binding: aBinding outcome: anOutcome revision: aRevision manifest: aManifest effects: someEffects [
	"CMP (R8): someEffects are [ordinal, effectId, instruction]; the record carries each instruction's digest."
	^ { 30. aKey. aBinding. anOutcome. aRevision. aManifest.
		(someEffects collect: [ :each | { each first. each at: 2. self digestOf: (each at: 3) } ]) asArray }
]

{ #category : #rejections }
TesseraRecords class >> crossHomeTransaction: aReference [
	^ self rejection: 3 detail: (TesseraValues structureOf: aReference)
]

{ #category : #bindings }
TesseraRecords class >> declared: someEntries [
	"The declared dependencies of a binding: each read: or test: entry, its reference as a structure, in ascending order of the references' canonical bytes (R6)."
	| entries |
	entries := (someEntries collect: [ :entry | { entry first. TesseraValues structureOf: (entry at: 2) } ]) asArray.
	^ (entries sorted: [ :x :y | (self isBytes: (TesseraTce encode: (y at: 2)) before: (TesseraTce encode: (x at: 2))) not ]) asArray
]

{ #category : #encoding }
TesseraRecords class >> digestOf: aStructure [
	"H of the record's canonical bytes (R0)."
	^ TesseraSha384 digestOf: (TesseraTce encode: aStructure)
]

{ #category : #encoding }
TesseraRecords class >> encode: aStructure [
	^ TesseraTce encode: aStructure
]

{ #category : #rejections }
TesseraRecords class >> failedPrecondition: anIndex [
	^ self rejection: 2 detail: anIndex
]

{ #category : #rejections }
TesseraRecords class >> immutabilityViolation: aReferenceOrNil [
	"nil for a temporary (R7)."
	^ self rejection: 4 detail: (TesseraValues structureOf: aReferenceOrNil)
]

{ #category : #checking }
TesseraRecords class >> isBytes: aByteArray before: anotherByteArray [
	"Strictly before, in the order of bytes: lexicographic, a prefix first."
	1 to: (aByteArray size min: anotherByteArray size) do: [ :i |
		(aByteArray at: i) = (anotherByteArray at: i) ifFalse: [ ^ (aByteArray at: i) < (anotherByteArray at: i) ] ].
	^ aByteArray size < anotherByteArray size
]

{ #category : #results }
TesseraRecords class >> isResultValue: aStructure [
	aStructure isArray ifFalse: [ ^ true ].
	(aStructure first = 6 or: [ aStructure first = 9 ]) ifTrue: [ ^ false ].
	aStructure first = 5 ifTrue: [ ^ (aStructure at: 2) allSatisfy: [ :each | self isResultValue: each ] ].
	^ true
]

{ #category : #records }
TesseraRecords class >> journalRegistrationKey: aKey binding: aBinding transition: aTransition receipt: aReceipt effects: someEffects [
	"JREG (R8): someEffects are [ordinal, effectId, instruction]."
	^ { 33. aKey. aBinding. aTransition. self digestOf: aReceipt. someEffects asArray }
]

{ #category : #keys }
TesseraRecords class >> keyTimeline: aTimeline home: aHome caller: aCaller session: aSession token: aToken [
	"KEY (R6): [10, timelineId, homeId, callerIdentity, sessionId, token]."
	^ { 10.
		self checkUnsigned: aTimeline named: 'timelineId'.
		self checkUnsigned: aHome named: 'homeId'.
		self checkBytes: aCaller named: 'callerIdentity'.
		self checkUnsigned: aSession named: 'sessionId'.
		self checkBytes: aToken named: 'token' }
]

{ #category : #rejections }
TesseraRecords class >> notYetPublished: aReference home: aHome position: aRevision [
	^ self rejection: 10 detail: { TesseraValues structureOf: aReference. aHome. aRevision }
]

{ #category : #rejections }
TesseraRecords class >> objectGone: aReference home: aHome position: aRevision [
	^ self rejection: 11 detail: { TesseraValues structureOf: aReference. aHome. aRevision }
]

{ #category : #records }
TesseraRecords class >> outboxItemKey: aKey binding: aBinding receipt: aReceipt transition: aTransition ordinal: anOrdinal count: aCount effectId: anEffectId instruction: anInstruction [
	"OBX (R8): one self-contained item per effect."
	^ { 32. aKey. aBinding. self digestOf: aReceipt. aTransition. { anOrdinal. aCount. anEffectId }. anInstruction }
]

{ #category : #queries }
TesseraRecords class >> queryKeyPreimageTimeline: aTimeline home: aHome caller: aCaller query: aQuery [
	"SKEY (R6): [13, timelineId, homeId, callerIdentity, H(TCE(QUERY))]; the query key is its digest."
	^ { 13. aTimeline. aHome. aCaller. self digestOf: aQuery }
]

{ #category : #queries }
TesseraRecords class >> queryReceiver: aReference operation: anOperation arguments: someArguments declared: someDeclared [
	"QUERY (R6): [12, receiver, operation, arguments, declared]."
	^ { 12.
		TesseraValues structureOf: aReference.
		anOperation.
		(someArguments collect: [ :each | TesseraValues structureOf: each ]) asArray.
		self checkDeclared: someDeclared asArray }
]

{ #category : #bindings }
TesseraRecords class >> read: aReference [
	"A declared dependency for reading (§1.2, rule 2)."
	^ { 1. aReference }
]

{ #category : #records }
TesseraRecords class >> readObservationQuery: aQuery revision: aRevision result: aResult [
	"OBS of kind 2 (R8): a strict read, its subject the query's digest."
	^ { 31. 2. self digestOf: aQuery. aRevision. aResult }
]

{ #category : #receipts }
TesseraRecords class >> receiptKey: aKey binding: aBinding revision: aRevision manifest: aManifest outcome: anOutcome effects: someEffects [
	"RCPT (R7): [22, KEY, H(TCE(BIND)), homeRevision, manifestIdentity, outcome, effects]; each effect [ordinal, effectId]."
	^ { 22. aKey. self digestOf: aBinding. aRevision. aManifest. anOutcome. someEffects asArray }
]

{ #category : #records }
TesseraRecords class >> lateKey: aKey lineage: aLineage record: recordBytes serving: aServingLineage revision: aRevision [
	"LATE (approved for the edition after 18; T93, T96): [51, KEY, lineage, H(TCE(record)), [servingLineage, homeRevision]]: the request of aKey completed in recovery lineage aLineage, and the state that aServingLineage goes on from lacks its change. recordBytes are those of the record that stands beside this one, the receipt of a commit or the REJ of a rejection; aRevision is the home's where the finding was recorded."
	^ { 51. aKey. aLineage. TesseraSha384 digestOf: recordBytes. { aServingLineage. aRevision } }
]

{ #category : #checking }
TesseraRecords class >> refuse: aString [
	^ TesseraEncodingError new signal: 'malformed: ' , aString
]

{ #category : #rejections }
TesseraRecords class >> rejection: aReason detail: aDetail [
	"REJ (R7): [21, reason, detail]."
	^ { 21. aReason. aDetail }
]

{ #category : #results }
TesseraRecords class >> result: aValue [
	"RES (R7): schema 1, version 1, a value of kinds nil to 5, 7 and 8 (and the port's floats). One that must be longer than the result bound is refused before it is encoded (TesseraLengthError)."
	^ self result: aValue within: (TesseraByteBudget of: TesseraProfile resultBound)
]

{ #category : #results }
TesseraRecords class >> result: aValue within: aBudget [
	"The RES of aValue, its bytes counted in aBudget: aValue stands one deeper than the RES, and that one deeper than the records that hold it (levelsAroundOutcome)."
	| structure |
	structure := TesseraValues structureOf: aValue depth: self levelsAroundOutcome + 2 within: aBudget.
	(self isResultValue: structure) ifFalse: [ ^ self refuse: 'a result holding a stored reference or a block' ].
	^ { 20. 1. 1. structure }
]

{ #category : #bindings }
TesseraRecords class >> sendOperation: aSymbol [
	"A send of the selector to the receiver with the arguments (R6)."
	^ { 1. aSymbol utf8Encoded }
]

{ #category : #records }
TesseraRecords class >> statusAnswer: aSymbol [
	"The answer code of a status observation (R8): 0 Unrecorded to 7 SessionRetired with HadAdmissions. The answer names the status alone, and RetiredRequest is 4 whatever its disposition, which is the key's retirement evidence (TESSERA v1.6 L923; slice 5o withdrew the port's answers 8 and 9 of decision T40, which carried it)."
	^ (#(#unrecorded #committed #rejected #closedSession #retiredRequest #sessionRetired #sessionRetiredNoAdmissions #sessionRetiredHadAdmissions) indexOf: aSymbol) - 1
]

{ #category : #records }
TesseraRecords class >> statusObservationKey: aKey revision: aRevision answer: anAnswerSymbol [
	"OBS of kind 1 (R8): a key's durable status."
	| code |
	code := self statusAnswer: anAnswerSymbol.
	code < 0 ifTrue: [ ^ self refuse: 'no status answer ' , anAnswerSymbol printString ].
	^ { 31. 1. aKey. aRevision. code }
]

{ #category : #bindings }
TesseraRecords class >> test: aReference [
	"A declared dependency for its flag alone (§1.2, rule 2)."
	^ { 2. aReference }
]

{ #category : #records }
TesseraRecords class >> transitionGroup: aGroupLogIdentity term: aTerm index: anIndex home: aHome revision: aRevision [
	"A transition's identity (R8): [groupLogIdentity, term, index, homeId, homeRevision]."
	^ { self checkBytes: aGroupLogIdentity named: 'groupLogIdentity'. aTerm. anIndex. aHome. aRevision }
]

{ #category : #rejections }
TesseraRecords class >> undeclaredRead: aReference [
	^ self rejection: 9 detail: (TesseraValues structureOf: aReference)
]

{ #category : #rejections }
TesseraRecords class >> unpublishedForkObject: aReference home: aHome [
	^ self rejection: 5 detail: { TesseraValues structureOf: aReference. aHome }
]

{ #category : #snapshots }
TesseraRecords class >> snapshotSelector [
	"The port's snapshot operation (ADR-T01 D.11, the decision T53): a strict query sending it to an object of a home is answered with the snapshot of the object's graph (SNAP, snapshotRevision:root:classes:versions:outside:), read from the home's applied versions; no method of the object's class runs, whatever it defines."
	^ #tesseraSnapshot
]

{ #category : #bounds }
TesseraRecords class >> levelsAroundOutcome [
	"A completion (CMP), a receipt, an observation and an outbox item each hold a binding, a result or a rejection one level down (TESSERA §1.3, 'The bounds of the encoding'), so that each of these nests at most 4,095 levels by itself."
	^ 1
]

{ #category : #bounds }
TesseraRecords class >> levelsAroundInstruction [
	"A journal registration (JREG) holds an instruction three levels down (TESSERA §1.3), and so does a home's transition (TesseraHomeEntries): it nests at most 4,093 levels by itself."
	^ 3
]

{ #category : #snapshots }
TesseraRecords class >> snapshotRevision: aRevision root: anOid classes: someClasses versions: someVersions outside: someOids [
	"SNAP, the port's record 90 (ADR-T01 D.11, the decision T53; tessera/docs/edition.md): [90, revision, rootOid, classes, versions, outside] — the home's revision the snapshot was read at; the root's OID; per class of a version, [classOid, name, [instance-variable name, ...]], names as UTF-8 bytes, a kernel collection's list empty, in ascending order of class OID (T55); the canonical bytes of every version (OBJ, R3) of the home's objects the root reaches through stored references, the root's among them, in ascending order of OID (bytes since edition MT-4, so that a version may nest as deep as it may by itself: TESSERA §1.3); the OIDs of other homes those versions refer to, ascending, each once."
	^ { 90. aRevision. anOid. someClasses asArray. someVersions asArray. someOids asArray }
]

{ #category : #snapshots }
TesseraRecords class >> checkSnapshot: aStructure [
	"aStructure with its versions decoded, if it is a well-formed SNAP (snapshotRevision:root:classes:versions:outside:), else TesseraEncodingError: its fields of their kinds, each class entry [classOid, name, names], each version the bytes of an OBJ (TesseraObjectVersions checkForeign:), the root's among them."
	| root versions |
	(aStructure isArray and: [ aStructure size = 6 and: [ aStructure first = 90 ] ]) ifFalse: [ ^ self refuse: 'not a snapshot (SNAP, record 90)' ].
	((aStructure at: 2) isInteger and: [ (aStructure at: 3) class == ByteArray and: [ (aStructure at: 4) isArray and: [ (aStructure at: 5) isArray and: [ (aStructure at: 6) isArray ] ] ] ]) ifFalse: [ ^ self refuse: 'a snapshot with a field of another kind' ].
	(aStructure at: 4) do: [ :each |
		(each isArray and: [ each size = 3 and: [ (each at: 1) class == ByteArray and: [ (each at: 2) class == ByteArray and: [ (each at: 3) isArray ] ] ] ]) ifFalse: [ ^ self refuse: 'a snapshot class entry of another form' ] ].
	versions := (aStructure at: 5) collect: [ :each |
		each class == ByteArray ifFalse: [ ^ self refuse: 'a snapshot version that is no byte string' ].
		TesseraObjectVersions checkForeign: (TesseraTce decode: each) ].
	root := aStructure at: 3.
	(versions anySatisfy: [ :each | (TesseraObjectVersions oidOf: each) = root ]) ifFalse: [ ^ self refuse: 'a snapshot without its root' ].
	((aStructure at: 6) allSatisfy: [ :each | each class == ByteArray ]) ifFalse: [ ^ self refuse: 'a snapshot with an outside OID of another kind' ].
	^ { 90. aStructure at: 2. root. aStructure at: 4. versions asArray. aStructure at: 6 }
]

{ #category : #snapshots }
TesseraRecords class >> classesSelector [
	"The port's operation that names classes (ADR-T01 D.11, the decision T54): a strict query sending it, with an Array of OIDs, to any object of a home is answered with the names of the classes of the objects those OIDs name there (TesseraHome classesOutcomeOf:), so that a level1 copy makes stand-ins of the right classes for the objects of another home it keeps; no method of the receiver's class runs."
	^ #tesseraClassesOf:
]

{ #category : #records }
TesseraRecords class >> journalRegistrationOf: someOutboxItems [
	"JREG (R8) of one key's complete association, from its OBX items alone (§6.4.1 L1605–L1609, §1.5: the self-contained item holds all of it; TM6's slice 6h): the key, binding, transition and receipt digest the items share, and their effects as [ordinal, effectId, instruction] in the order of their ordinals. someOutboxItems are the decoded OBX structures, [32, KEY, BIND, H(RCPT), transition, [ordinal, count, effectId], instruction]."
	| items first |
	items := someOutboxItems asArray sorted: [ :a :b | ((a at: 6) at: 1) <= ((b at: 6) at: 1) ].
	first := items first.
	^ { 33. first at: 2. first at: 3. first at: 5. first at: 4. (items collect: [ :each | { (each at: 6) at: 1. (each at: 6) at: 3. each at: 7 } ]) asArray }
]

{ #category : #restoration }
TesseraRecords class >> keyFrom: someBytes [
	"The KEY (edition 18, R6) that someBytes are, [10, timeline, home, caller, session, token], or nil, as a home reads one (TesseraHome keyFrom:)."
	| key |
	(someBytes class == ByteArray and: [ someBytes size <= TesseraProfile keyBound ]) ifFalse: [ ^ nil ].
	key := self decoded: someBytes.
	^ (self is: key tagged: 10 size: 6) ifFalse: [ nil ] ifTrue: [
		((key at: 2) isInteger and: [ (key at: 3) isInteger and: [ (key at: 5) isInteger and: [ (key at: 4) class == ByteArray and: [ (key at: 6) class == ByteArray ] ] ] ]) ifTrue: [ key ] ifFalse: [ nil ] ]
]

{ #category : #restoration }
TesseraRecords class >> decoded: someBytes [
	"The structure that someBytes encode, or nil."
	^ someBytes class == ByteArray
		ifTrue: [ [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ] ]
		ifFalse: [ nil ]
]

{ #category : #restoration }
TesseraRecords class >> is: aStructure tagged: aNumber size: aSize [
	^ aStructure isArray and: [ aStructure size = aSize and: [ aStructure first = aNumber ] ]
]

{ #category : #restoration }
TesseraRecords class >> isReport: aStructure [
	"Whether aStructure is a report about a home as a reconciliation makes it (TesseraReconciliation reportOn:issuedIn:from:through:evidence:since:): the lineage that issued the sessions, the settled runs, { low. high } each, the KEYs proved never admitted, as bytes, the digest of the evidence, the findings (isFinding:), and { session. digest of its table } each."
	^ aStructure isArray and: [ aStructure size = 6 and: [
		(aStructure first isInteger and: [ aStructure first > 0 ])
			and: [ (self arePairs: (aStructure at: 2) first: #isInteger last: #isInteger)
			and: [ ((aStructure at: 3) isArray and: [ (aStructure at: 3) allSatisfy: [ :each | each class == ByteArray ] ])
			and: [ (aStructure at: 4) class == ByteArray
			and: [ (self arePairs: (aStructure at: 6) first: #isInteger last: #isBytes)
			and: [ (aStructure at: 5) isArray and: [ (aStructure at: 5) allSatisfy: [ :each | self isFinding: each ] ] ] ] ] ] ] ] ]
]

{ #category : #restoration }
TesseraRecords class >> arePairs: aStructure first: aKind last: anotherKind [
	"Whether aStructure is an array of pairs of these kinds: #isInteger, #isBytes, or #isCoded for the bytes of something encoded."
	^ aStructure isArray and: [ aStructure allSatisfy: [ :each |
		each isArray and: [ each size = 2 and: [ (self is: each first of: aKind) and: [ self is: each last of: anotherKind ] ] ] ] ]
]

{ #category : #restoration }
TesseraRecords class >> is: aStructure of: aKind [
	aKind == #isInteger ifTrue: [ ^ aStructure isInteger ].
	aKind == #isBytes ifTrue: [ ^ aStructure class == ByteArray ].
	^ (self decoded: aStructure) notNil
]

{ #category : #restoration }
TesseraRecords class >> isFinding: aStructure [
	"Whether aStructure tells of a request that completed, { KEY. the binding's digest. the outcome, RES or REJ. the receipt of that KEY. the effects held, { effect ID. item } each. the binding, BIND, or nil }, each but the digest as its encoding. A home commits it, and every replica has to be able to apply it and to tell it, and a later reconciliation to read it again."
	| key outcome receipt |
	(aStructure isArray and: [ aStructure size = 6 and: [ (aStructure at: 2) class == ByteArray ] ]) ifFalse: [ ^ false ].
	key := self keyFrom: aStructure first.
	outcome := self decoded: (aStructure at: 3).
	receipt := self decoded: (aStructure at: 4).
	^ key notNil
		and: [ ((self is: outcome tagged: 20 size: 4) or: [ self is: outcome tagged: 21 size: 3 ])
		and: [ ((self is: receipt tagged: 22 size: 7) and: [ (TesseraTce encode: (receipt at: 2)) = aStructure first and: [ self arePairs: receipt last first: #isInteger last: #isBytes ] ])
		and: [ (self arePairs: (aStructure at: 5) first: #isBytes last: #isCoded)
		and: [ aStructure last isNil or: [ self is: (self decoded: aStructure last) tagged: 11 size: 6 ] ] ] ] ]
]
