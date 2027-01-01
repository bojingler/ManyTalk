"TesseraValues and TesseraRecords against TESSERA's reproducibility part, edition 18: the values VAL-01 to VAL-08 and their round trips; the request key KEY-01; the bindings BIND-01 to BIND-09 with the equalities the vector file states, and BIND-10 refused as malformed; the queries QRY-01 and QRY-02 and the query key's preimage SKEY-01; the results RES-01 and RES-02; the rejections REJ-01 to REJ-08; the receipts RCPT-01 and RCPT-02, the completion CMP-01, the observations OBS-01 to OBS-04, the outbox item OBX-01 and the journal registration JREG-01, whose digests SHA-384 computes; and the transition charges CHG-01 to CHG-03. The two block code identities and the manifest identity are taken from the vectors' bytes, since TIS-1's code records are not reproduced (decision T1)."
Class {
	#name : #TesseraRecordsTest,
	#superclass : #TestCase,
	#category : 'Tessera-Tests'
}

{ #category : #helpers }
TesseraRecordsTest >> assert: aStructure is: aHexString named: anId [
	self
		assert: (TesseraTce hexOf: (TesseraTce encode: aStructure)) = aHexString
		description: anId , ' is not reproduced'
]

{ #category : #fixtures }
TesseraRecordsTest >> bind01 [
	^ self blockBinding: self blockA receiver: self q1 input: self q1
]

{ #category : #fixtures }
TesseraRecordsTest >> blockA [
	"The code identity of the block of BIND-01, from the vector's bytes."
	^ self bytes: '54e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade4'
]

{ #category : #fixtures }
TesseraRecordsTest >> blockB [
	"The code identity of the block of BIND-04, from the vector's bytes."
	^ self bytes: '2bb931842017e16aa587ecd01d6d3d416586bde9151befe91c14930610b2861e20b8cefcaf2647a14d9cc63d0afcc81f'
]

{ #category : #fixtures }
TesseraRecordsTest >> blockBinding: aCodeIdentity receiver: aReceiver input: anInput [
	^ TesseraRecords
		bindingReceiver: aReceiver
		operation: (TesseraRecords blockOperation: (TesseraBlockValue codeIdentity: aCodeIdentity inputs: { anInput }))
		arguments: #()
		preconditions: #()
		declared: #()
]

{ #category : #helpers }
TesseraRecordsTest >> bytes: aHexString [
	^ TesseraTce bytesFromHex: aHexString
]

{ #category : #fixtures }
TesseraRecordsTest >> d1 [
	^ TesseraQualifiedReference timeline: 1 oid: (self bytes: '000b0000000000000000000000000001')
]

{ #category : #fixtures }
TesseraRecordsTest >> d2 [
	^ TesseraQualifiedReference timeline: 1 oid: (self bytes: '000b0000000000000000000000000002')
]

{ #category : #fixtures }
TesseraRecordsTest >> eid [
	^ self bytes: '00000000000000000000000000000e01'
]

{ #category : #fixtures }
TesseraRecordsTest >> instruction [
	^ TesseraValues structureOf: { #ShipOrder. 1001 }
]

{ #category : #fixtures }
TesseraRecordsTest >> key [
	^ TesseraRecords keyTimeline: 1 home: 7 caller: 'caller-A' utf8Encoded session: 1001 token: #[0 1]
]

{ #category : #fixtures }
TesseraRecordsTest >> manifest [
	"The manifest identity of MAN-01, from the vector file."
	^ self bytes: 'eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155'
]

{ #category : #fixtures }
TesseraRecordsTest >> o1 [
	^ self bytes: '000a0000000000000000000000000001'
]

{ #category : #fixtures }
TesseraRecordsTest >> o2 [
	^ self bytes: '000a0000000000000000000000000002'
]

{ #category : #fixtures }
TesseraRecordsTest >> q1 [
	^ TesseraQualifiedReference timeline: 1 oid: self o1
]

{ #category : #fixtures }
TesseraRecordsTest >> q2 [
	^ TesseraQualifiedReference timeline: 1 oid: self o2
]

{ #category : #fixtures }
TesseraRecordsTest >> query01 [
	^ TesseraRecords queryReceiver: self q1 operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #()
]

{ #category : #fixtures }
TesseraRecordsTest >> receiptWithEffect [
	^ TesseraRecords receiptKey: self key binding: self bind01 revision: 314 manifest: self manifest outcome: (TesseraRecords result: 0) effects: { { 1. self eid } }
]

{ #category : #tests }
TesseraRecordsTest >> testAMalformedBindingIsRefused [
	"BIND-10: its declarations out of order; a repeated declaration too."
	self
		should: [ TesseraRecords bindingFromBytes: (self bytes: '860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a00000000000000000000000000028082820283070150000b0000000000000000000000000002820183070150000b0000000000000000000000000001') ]
		raise: TesseraEncodingError.
	self
		should: [ self transfer: { 5 } declared: { TesseraRecords read: self d1. TesseraRecords test: self d1 } ]
		raise: TesseraEncodingError.
	self assert: (TesseraTce encode: (TesseraRecords bindingFromBytes: (TesseraTce encode: self bind01))) = (TesseraTce encode: self bind01)
]

{ #category : #tests }
TesseraRecordsTest >> testTheBlockBindings [
	| bind01 |
	bind01 := TesseraTce encode: self bind01.
	self assert: self bind01 is: '860b83070150000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a0000000000000000000000000001808080' named: 'BIND-01'.
	self assert: (TesseraTce encode: self bind01) = bind01 description: 'BIND-02 equals BIND-01'.
	self deny: (TesseraTce encode: (self blockBinding: self blockA receiver: self q1 input: self q2)) = bind01 description: 'BIND-03, another captured input'.
	self deny: (TesseraTce encode: (self blockBinding: self blockB receiver: self q1 input: self q1)) = bind01 description: 'BIND-04, another code identity'.
	self
		deny: (TesseraTce encode: (self blockBinding: self blockA receiver: (TesseraQualifiedReference timeline: 2 oid: self o1) input: self q1)) = bind01
		description: 'BIND-05, another timeline of the receiver'.
	self assert: (self blockBinding: self blockB receiver: self q1 input: self q1) is: '860b83070150000a00000000000000000000000000018202830958302bb931842017e16aa587ecd01d6d3d416586bde9151befe91c14930610b2861e20b8cefcaf2647a14d9cc63d0afcc81f8183070150000a0000000000000000000000000001808080' named: 'BIND-04'
]

{ #category : #tests }
TesseraRecordsTest >> testTheCompletionAndTheObservations [
	self
		assert: (TesseraRecords completionKey: self key binding: self bind01 outcome: (TesseraRecords result: 0) revision: 314 manifest: self manifest effects: { { 1. self eid. self instruction } })
		is: '87181e860a01074863616c6c65722d411903e9420001860b83070150000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a0000000000000000000000000001808080841401010019013a5830eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa1558183015000000000000000000000000000000e015830887e24853fd671e41d385d8e7a39295e29d7a6572c50ccbcc1fec80a245a7f7f1d2ef79e6df938a60cf92a0efd6de890'
		named: 'CMP-01'.
	self assert: (TesseraRecords statusObservationKey: self key revision: 315 answer: #committed) is: '85181f01860a01074863616c6c65722d411903e942000119013b01' named: 'OBS-01'.
	self
		assert: (TesseraRecords readObservationQuery: self query01 revision: 315 result: (TesseraRecords result: 0))
		is: '85181f025830ab4f7980e13feb57c396a236bae44f22d50a677da4f5e3abc6435722f1ce2d02b2bb43329b58464fe35042f443aa582319013b8414010100'
		named: 'OBS-02'.
	self assert: (TesseraRecords statusObservationKey: self key revision: 315 answer: #sessionRetiredNoAdmissions) is: '85181f01860a01074863616c6c65722d411903e942000119013b06' named: 'OBS-03'.
	self assert: (TesseraRecords statusObservationKey: self key revision: 315 answer: #sessionRetiredHadAdmissions) is: '85181f01860a01074863616c6c65722d411903e942000119013b07' named: 'OBS-04'
]

{ #category : #tests }
TesseraRecordsTest >> testTheKey [
	self assert: self key is: '860a01074863616c6c65722d411903e9420001' named: 'KEY-01'
]

{ #category : #tests }
TesseraRecordsTest >> testTheOutboxItemAndTheRegistration [
	self
		assert: (TesseraRecords outboxItemKey: self key binding: self bind01 receipt: self receiptWithEffect transition: self transition ordinal: 1 count: 1 effectId: self eid instruction: self instruction)
		is: '871820860a01074863616c6c65722d411903e9420001860b83070150000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a00000000000000000000000000018080805830a265cc70e2130a3fdc57f0d18dbfdda17a079d542fb3827a4943c2e288aed43d15f8bf638503bda4fa0cacfd458d13a3854767726f75702d33051923290719013a8301015000000000000000000000000000000e01820582820349536869704f726465721903e9'
		named: 'OBX-01'.
	self
		assert: (TesseraRecords journalRegistrationKey: self key binding: self bind01 transition: self transition receipt: self receiptWithEffect effects: { { 1. self eid. self instruction } })
		is: '861821860a01074863616c6c65722d411903e9420001860b83070150000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a0000000000000000000000000001808080854767726f75702d33051923290719013a5830a265cc70e2130a3fdc57f0d18dbfdda17a079d542fb3827a4943c2e288aed43d15f8bf638503bda4fa0cacfd458d13a38183015000000000000000000000000000000e01820582820349536869704f726465721903e9'
		named: 'JREG-01'
]

{ #category : #tests }
TesseraRecordsTest >> testTheQueries [
	self assert: self query01 is: '850c83070150000a0000000000000000000000000001820145636f756e748080' named: 'QRY-01'.
	self
		assert: (TesseraRecords queryKeyPreimageTimeline: 1 home: 7 caller: 'caller-A' utf8Encoded query: self query01)
		is: '850d01074863616c6c65722d415830ab4f7980e13feb57c396a236bae44f22d50a677da4f5e3abc6435722f1ce2d02b2bb43329b58464fe35042f443aa5823'
		named: 'SKEY-01'.
	self
		assert: (TesseraRecords queryReceiver: self q1 operation: (TesseraRecords sendOperation: #count) arguments: #() declared: (TesseraRecords declared: { TesseraRecords read: self d1 }))
		is: '850c83070150000a0000000000000000000000000001820145636f756e748081820183070150000b0000000000000000000000000001'
		named: 'QRY-02'
]

{ #category : #tests }
TesseraRecordsTest >> testTheReceipts [
	self
		assert: (TesseraRecords receiptKey: self key binding: self bind01 revision: 314 manifest: self manifest outcome: (TesseraRecords result: 0) effects: #())
		is: '8716860a01074863616c6c65722d411903e94200015830bb5807eab3d7cc4bec8dece3fea751526a5011dbe619498d576af74743da89995da21ce8bdcbd8cb029d2f26adb652c319013a5830eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155841401010080'
		named: 'RCPT-01'.
	self
		assert: self receiptWithEffect
		is: '8716860a01074863616c6c65722d411903e94200015830bb5807eab3d7cc4bec8dece3fea751526a5011dbe619498d576af74743da89995da21ce8bdcbd8cb029d2f26adb652c319013a5830eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa15584140101008182015000000000000000000000000000000e01'
		named: 'RCPT-02'
]

{ #category : #tests }
TesseraRecordsTest >> testTheRejections [
	self assert: (TesseraRecords applicationFailure: #outOfStock) is: '83150182034a6f75744f6653746f636b' named: 'REJ-01'.
	self assert: (TesseraRecords failedPrecondition: 0) is: '83150200' named: 'REJ-02'.
	self assert: (TesseraRecords crossHomeTransaction: self q2) is: '83150383070150000a0000000000000000000000000002' named: 'REJ-03'.
	self assert: (TesseraRecords immutabilityViolation: self q2) is: '83150483070150000a0000000000000000000000000002' named: 'REJ-04'.
	self assert: (TesseraRecords unpublishedForkObject: self q2 home: 9) is: '8315058283070150000a000000000000000000000000000209' named: 'REJ-05'.
	self assert: (TesseraRecords undeclaredRead: self q2) is: '83150983070150000a0000000000000000000000000002' named: 'REJ-06'.
	self assert: (TesseraRecords notYetPublished: self q2 home: 9 position: 314) is: '83150a8383070150000a00000000000000000000000000020919013a' named: 'REJ-07'.
	self assert: (TesseraRecords objectGone: self q2 home: 9 position: 314) is: '83150b8383070150000a00000000000000000000000000020919013a' named: 'REJ-08'
]

{ #category : #tests }
TesseraRecordsTest >> testTheResults [
	self assert: (TesseraRecords result: 0) is: '8414010100' named: 'RES-01'.
	self
		assert: (TesseraRecords result: { 'ok'. self q2. TesseraVersionReference timeline: 1 oid: self o1 revision: 42 })
		is: '841401018205838202426f6b83070150000a000000000000000000000000000284080150000a0000000000000000000000000001182a'
		named: 'RES-02'.
	self should: [ TesseraRecords result: (TesseraStoredReference oid: self o1) ] raise: TesseraEncodingError
]

{ #category : #tests }
TesseraRecordsTest >> testTheSendBindings [
	self assert: (self transfer: { 5. self q2 } declared: #()) is: '860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a00000000000000000000000000028080' named: 'BIND-06'.
	self assert: (self transfer: { self q2. 5 } declared: #()) is: '860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a8283070150000a0000000000000000000000000002058080' named: 'BIND-07'.
	self
		assert: (self transfer: { 5. self q2 } declared: { TesseraRecords test: self d2. TesseraRecords read: self d1 })
		is: '860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a00000000000000000000000000028082820183070150000b0000000000000000000000000001820283070150000b0000000000000000000000000002'
		named: 'BIND-08, its declarations given out of order'.
	self
		assert: (self transfer: { 5. self q2 } declared: { TesseraRecords read: self d2. TesseraRecords test: self d1 })
		is: '860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a00000000000000000000000000028082820283070150000b0000000000000000000000000001820183070150000b0000000000000000000000000002'
		named: 'BIND-09'
]

{ #category : #tests }
TesseraRecordsTest >> testTheTransitionCharges [
	"CHG-01 to CHG-03 (R5.5): OBJ-01 decoded from its vector's bytes, RES-01, the instruction of OBX-01, the reason of REJ-01."
	| object |
	object := TesseraTce decode: (self bytes: '880150000a00000000000000000000000000015000000000000000000000000000000c01010000a2010102820650000a0000000000000000000000000002f6').
	self assert: (TesseraRecords chargeOfBinding: self bind01 dependencies: 1 objects: { object } outcome: (TesseraRecords result: 0) effects: #()) equals: 200.
	self assert: (TesseraRecords chargeOfBinding: self bind01 dependencies: 1 objects: { object } outcome: (TesseraRecords result: 0) effects: { { self key. self instruction } }) equals: 465.
	self assert: (TesseraRecords chargeOfBinding: self bind01 dependencies: 1 objects: #() outcome: (TesseraRecords applicationFailure: #outOfStock) effects: #()) equals: 148
]

{ #category : #tests }
TesseraRecordsTest >> testTheValueVectors [
	{ { 'VAL-01'. $A. '82011841' }. { 'VAL-02'. 'hi'. '8202426869' }. { 'VAL-03'. #count. '820345636f756e74' }.
	  { 'VAL-04'. #[0 255]. '82044200ff' }. { 'VAL-05'. { 1. #a. nil }. '8205830182034161f6' }.
	  { 'VAL-06'. TesseraStoredReference oid: self o1. '820650000a0000000000000000000000000001' }.
	  { 'VAL-07'. self q1. '83070150000a0000000000000000000000000001' }.
	  { 'VAL-08'. TesseraVersionReference timeline: 1 oid: self o1 revision: 42. '84080150000a0000000000000000000000000001182a' } }
		do: [ :vector |
			self assert: (TesseraValues structureOf: (vector at: 2)) is: (vector at: 3) named: (vector at: 1).
			self
				assert: (TesseraValues decode: (self bytes: (vector at: 3))) = (vector at: 2)
				description: (vector at: 1) , ' does not decode to its value' ]
]

{ #category : #tests }
TesseraRecordsTest >> testTheArrayLiteralsOfThePortsEdition [
	"LIT-01 to LIT-04 of edition MT-3 (tessera/docs/edition.md, section 7; T74): an array literal is a value of a kind of its own, 64, and comes back as itself, == to the literal; an Array with the same elements stays R2's tuple, and the two are never equal."
	{ { 'LIT-01'. #(1 #a nil). '821840830182034161f6' }.
	  { 'LIT-02'. #(). '82184080' }.
	  { 'LIT-03'. #(1 #(2 3)). '8218408201821840820203' }.
	  { 'LIT-04'. #('hi' $A #[0 255] true). '8218408482024268698201184182044200fff5' } }
		do: [ :vector |
			self assert: (TesseraValues structureOf: (vector at: 2)) is: (vector at: 3) named: (vector at: 1).
			self
				assert: (TesseraValues decode: (self bytes: (vector at: 3))) == (vector at: 2)
				description: (vector at: 1) , ' does not decode to its literal' ].
	self assert: (TesseraValues decode: (self bytes: '8205830182034161f6')) class == Array
]

{ #category : #tests }
TesseraRecordsTest >> testWhatNoArrayLiteralHoldsIsRefused [
	"An array literal holds what §1.11 of the Foundation lets it hold: no tuple, no reference, no block; and kind 64 has one field, an array."
	#('8218408182058101' '82184081820650000a0000000000000000000000000001' '82184005' '83184080' '811840')
		do: [ :hex | self should: [ TesseraValues decode: (self bytes: hex) ] raise: TesseraEncodingError ]
]

{ #category : #fixtures }
TesseraRecordsTest >> transfer: someArguments declared: someEntries [
	^ TesseraRecords
		bindingReceiver: self q1
		operation: (TesseraRecords sendOperation: #transfer:to:)
		arguments: someArguments
		preconditions: #()
		declared: (TesseraRecords declared: someEntries)
]

{ #category : #fixtures }
TesseraRecordsTest >> transition [
	^ TesseraRecords transitionGroup: 'group-3' utf8Encoded term: 5 index: 9001 home: 7 revision: 314
]

{ #category : #tests }
TesseraRecordsTest >> testARetiredRequestObservationRecordsItsAnswerAlone [
	"TESSERA v1.6 L923 (slice 5o): a status observation records the status it found, and not what goes with it; RetiredRequest is R8's answer 4 whatever its disposition, which a checker finds from the key's retirement evidence. The port's answers 8 and 9 of decision T40, which carried the disposition, are withdrawn: OBS-01's key and revision with answer 4 end in 04, and the names of the withdrawn answers are answers no more."
	self assert: (TesseraRecords statusAnswer: #retiredRequest) equals: 4.
	self assert: (TesseraRecords statusObservationKey: self key revision: 315 answer: #retiredRequest) is: '85181f01860a01074863616c6c65722d411903e942000119013b04' named: 'OBS-01 with answer 4'.
	#(#retiredWasCommitted #retiredWasRejected) do: [ :each | self assert: (TesseraRecords statusAnswer: each) equals: -1 ]
]

{ #category : #tests }
TesseraRecordsTest >> testTheSnapshotRecordOfThePortsEdition [
	"SNAP, the port's record 90 (ADR-T01 D.11, the decision T53; tessera/docs/edition.md, vector SNAP-02, whose version is its canonical bytes since edition MT-4): a snapshot at revision 7 of an object of two named fields, its class named with its instance variables (T55), no object of another home; checkSnapshot: takes it back with its version decoded, and refuses a snapshot without its root, with a version that is no byte string, or of another tag."
	| root classOid named version bytes snapshot read |
	root := #[0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 2].
	classOid := (TesseraSha384 digestOf: (TesseraTce encode: { 4. 'TesseraItemFixture' utf8Encoded })) copyFrom: 1 to: 16.
	self assert: (TesseraTce hexOf: classOid) = '12f2d1432ae2708333035fc5b452ef28' description: 'the class OID (T14)'.
	named := Dictionary new.
	named at: 1 put: (TesseraValues structureOf: 'catalog').
	named at: 2 put: (TesseraValues structureOf: 3).
	version := TesseraObjectVersions oid: root classOid: classOid shape: 1 immutable: false format: 0 named: named indexed: nil.
	bytes := TesseraTce encode: version.
	snapshot := TesseraRecords
		snapshotRevision: 7
		root: root
		classes: { { classOid. 'TesseraItemFixture' utf8Encoded. { 'label' utf8Encoded. 'count' utf8Encoded } } }
		versions: { bytes }
		outside: #().
	self
		assert: snapshot
		is: '86185a07500000000000000001000000000000000281835012f2d1432ae2708333035fc5b452ef2852546573736572614974656d4669787475726582456c6162656c45636f756e74815836880150000000000000000100000000000000025012f2d1432ae2708333035fc5b452ef28010000a201820247636174616c6f670203f680'
		named: 'SNAP-02'.
	read := TesseraRecords checkSnapshot: (TesseraTce decode: (TesseraTce encode: snapshot)).
	self assert: read size equals: 6.
	self assert: (read at: 5) size equals: 1.
	self assert: (TesseraTce encode: (read at: 5) first) = bytes description: 'checkSnapshot: decodes its version'.
	#(1 2 3 4 6) do: [ :i | self assert: (TesseraTce encode: (read at: i)) equals: (TesseraTce encode: (snapshot at: i)) ].
	self should: [ TesseraRecords checkSnapshot: { 90. 7. root. #(). #(). #() } ] raise: TesseraEncodingError.
	self should: [ TesseraRecords checkSnapshot: { 90. 7. root. #(). { version }. #() } ] raise: TesseraEncodingError.
	self should: [ TesseraRecords checkSnapshot: { 91. 7. root. #(). { bytes }. #() } ] raise: TesseraEncodingError
]

{ #category : #'tests - bytes from outside' }
TesseraRecordsTest >> testNoFalsifiedValueIsTakenIll [
	"A reader of values answers or refuses, whatever stands where: text that is not UTF-8 among it, which the kernel would mend in silence."
	self
		assert: (TesseraFalsifier
			refutationsOf: { { 'values'. TesseraTce encode: { 5. { { 1. 97 }. { 2. 'ab' utf8Encoded }. { 3. 'c' utf8Encoded }. { 4. #[1] }. { 5. { 7 } }. { 6. ByteArray new: 16 }. { 7. 1. ByteArray new: 16 }. { 8. 1. ByteArray new: 16. 3 }. { 9. ByteArray new: 48. { { 5. { 1 } } } }. { 64. { 1. { 64. { 2 } } } } } } } }
			refusing: { TesseraEncodingError }
			do: [ :bytes | TesseraValues decode: bytes ])
		equals: ''.
	self should: [ TesseraValues decode: (TesseraTce encode: { 2. #[97 255] }) ] raise: TesseraEncodingError.
	self should: [ TesseraValues decode: (TesseraTce encode: { 3. #[195] }) ] raise: TesseraEncodingError.
	self assert: (TesseraValues decode: (TesseraTce encode: { 2. #[239 191 189] })) size equals: 1
]

{ #category : #'tests - bytes from outside' }
TesseraRecordsTest >> testNoFalsifiedSnapshotIsTakenIll [
	"A copy's snapshot comes from another home: it is read or refused, whatever stands where."
	| oid version |
	oid := ByteArray new: 16.
	version := TesseraObjectVersions oid: oid classOid: oid shape: 1 immutable: true format: 1 named: (Dictionary new at: 1 put: { 6. oid }; yourself) indexed: { 2. { 5. { { 6. oid }. nil } } }.
	self
		assert: (TesseraFalsifier
			refutationsOf: { { 'snapshot'. TesseraTce encode: { 90. 3. oid. { { oid. 'A' utf8Encoded. { 'a' utf8Encoded } } }. { TesseraTce encode: version }. { oid } } } }
			refusing: { TesseraEncodingError }
			do: [ :bytes | ((TesseraRecords checkSnapshot: (TesseraTce decode: bytes)) at: 5) do: [ :each | TesseraObjectVersions referencesOf: each; isImmutable: each ] ])
		equals: ''
]

{ #category : #'tests - nesting' }
TesseraRecordsTest >> testTheRecordsHoldWhatNestsAsDeepAsItMay [
	"§7.2 L2195, §1.3 L578 (TESSERA v1.6's fourteenth draft): a binding and a result of 4,095 levels and an instruction of 4,093 stand in the completion, the receipt, the observation, the outbox item and the journal registration that hold them, each encoded within R1's bound; one level more in any of them passes it."
	| nested binding result instruction holds |
	nested := [ :depth | (1 to: depth - 1) inject: #() asArray into: [ :inner :i | { inner } ] ].
	binding := [ :depth | { 11. nested value: depth - 1 } ].
	result := [ :depth | { 20. 1. 1. nested value: depth - 1 } ].
	instruction := nested.
	holds := [ :b :r :i | | transition receipt item |
		transition := TesseraRecords transitionGroup: #[1] term: 1 index: 2 home: 3 revision: 4.
		receipt := TesseraRecords receiptKey: self key binding: (binding value: b) revision: 4 manifest: self manifest outcome: (result value: r) effects: { { 1. self eid } }.
		item := TesseraRecords outboxItemKey: self key binding: (binding value: b) receipt: receipt transition: transition ordinal: 1 count: 1 effectId: self eid instruction: (instruction value: i).
		{ receipt.
			TesseraRecords completionKey: self key binding: (binding value: b) outcome: (result value: r) revision: 4 manifest: self manifest effects: { { 1. self eid. instruction value: i } }.
			TesseraRecords readObservationQuery: self query01 revision: 4 result: (result value: r).
			item.
			TesseraRecords journalRegistrationOf: { item } } ].
	(holds value: 4095 value: 4095 value: 4093) do: [ :each | self assert: (TesseraTce decode: (TesseraTce encode: each)) first equals: each first ].
	self should: [ (holds value: 4096 value: 4095 value: 4093) do: [ :each | TesseraTce encode: each ] ] raise: TesseraEncodingBoundError.
	self should: [ (holds value: 4095 value: 4096 value: 4093) do: [ :each | TesseraTce encode: each ] ] raise: TesseraEncodingBoundError.
	self should: [ (holds value: 4095 value: 4095 value: 4094) do: [ :each | TesseraTce encode: each ] ] raise: TesseraEncodingBoundError
]

{ #category : #tests }
TesseraRecordsTest >> testLateNamesTheLineageAndTheRecordBesideIt [
	"The two vectors with which the format was approved (T96), for the edition after 18: LATE beside a receipt and beside a rejection."
	| key receiptDigest rejectionDigest |
	key := { 10. 1. 7. 'caller-A' utf8Encoded. 1001. #[233 66] }.
	receiptDigest := self bytes: '3c57df04a63b754f527f745198f60b6419c5e36f436dba088f6f64a883663ca5f2e0ce97ecf6de6ee7cda29348c1b6aa'.
	rejectionDigest := self bytes: 'd48451171b2eb35061fc9495de56a86f88bf32f1b6eb00ecc7038c47f7570da04dbb10a2ca14c0f7aa0b2db6fbc72e7e'.
	{ receiptDigest -> '3c57df04a63b754f527f745198f60b6419c5e36f436dba088f6f64a883663ca5f2e0ce97ecf6de6ee7cda29348c1b6aa'.
	rejectionDigest -> 'd48451171b2eb35061fc9495de56a86f88bf32f1b6eb00ecc7038c47f7570da04dbb10a2ca14c0f7aa0b2db6fbc72e7e' } do: [ :each | | late |
		late := (TesseraRecords lateKey: key lineage: 1 record: #[1 2 3] serving: 2 revision: 402) copy.
		self assert: (late at: 4) equals: (TesseraSha384 digestOf: #[1 2 3]).
		late at: 4 put: each key.
		self assert: (TesseraTce encode: late) equals: (self bytes: '851833860a01074863616c6c65722d411903e942e942015830' , each value , '8202190192') ]
]

{ #category : #tests }
TesseraRecordsTest >> testWhatAReportIs [
	"Every part of a report about a home, good once and then each part wrong by itself."
	| good finding with key receipt |
	key := { 10. 1. 1. #[1]. 1001. #[7] }.
	receipt := [ :its :effects | TesseraTce encode: { 22. its. #[1]. 9. #[2]. 1. effects } ].
	finding := { TesseraTce encode: key. #[2]. TesseraTce encode: { 20. 1. 1. 5 }. receipt value: key value: { { 1. #[5] } }. { { #[5]. TesseraTce encode: 6 } }. nil }.
	good := { 1. { { 1. 9 }. { 12. 12 } }. { #[1]. #[2] }. #[7]. { finding }. { { 5. #[8] } } }.
	with := [ :some :place :value | | changed |
		changed := some asArray copy.
		changed at: place put: value.
		changed ].
	self assert: (TesseraRecords isReport: good).
	self assert: (TesseraRecords isReport: { 1. #(). #(). #[7]. #(). #() }).
	self assert: (TesseraRecords isReport: (with value: good value: 5 value: { with value: finding value: 6 value: (TesseraTce encode: { 11. nil. 1. #(). #(). nil }) })).
	self assert: (TesseraRecords isReport: (with value: good value: 5 value: { with value: finding value: 3 value: (TesseraTce encode: { 21. 1. nil }) })).
	{ nil. 7. #(). good copyFrom: 1 to: 5. good asArray copyWith: nil } do: [ :each | self deny: (TesseraRecords isReport: each) ].
	{ 1 -> nil. 1 -> 0. 2 -> nil. 2 -> { 1. 9 }. 2 -> { { 1 } }. 2 -> { { 1. #[1] } }. 2 -> { { nil. 1 } }. 3 -> #[1]. 3 -> { 1 }. 4 -> nil. 4 -> 5.
		5 -> 7. 5 -> { 7 }. 5 -> { #() }. 6 -> nil. 6 -> { 7 }. 6 -> { { 5. 8 } }. 6 -> { { #[5]. #[8] } } } do: [ :each |
			self deny: (TesseraRecords isReport: (with value: good value: each key value: each value)) ].
	"A KEY that is none, with a receipt that names the same."
	self deny: (TesseraRecords isReport: (with value: good value: 5 value: { with value: (with value: finding value: 1 value: (TesseraTce encode: { 10. 1. 1. 1. 1001. #[7] })) value: 4 value: (receipt value: { 10. 1. 1. 1. 1001. #[7] } value: #()) })).
	{ 1 -> 1. 1 -> #[]. 1 -> (TesseraTce encode: { 20. 1 }). 1 -> (TesseraTce encode: 10). 1 -> (TesseraTce encode: { 10. 1. 1. 1. 1001. #[7] }). 3 -> (TesseraTce encode: { 20 }). 3 -> (TesseraTce encode: { 21. 1 }). 4 -> (TesseraTce encode: 7). 4 -> (TesseraTce encode: { 22. key }). 4 -> (receipt value: { 10. 1. 1. #[1]. 1001. #[8] } value: #()). 4 -> (receipt value: key value: 7). 4 -> (receipt value: key value: { 7 }). 6 -> (TesseraTce encode: 9). 2 -> nil. 3 -> #(). 3 -> #[]. 3 -> #[255]. 3 -> (TesseraTce encode: { 30. 1 }). 3 -> (TesseraTce encode: #()). 4 -> nil. 4 -> #[]. 5 -> { { #[5]. #[] } }. 6 -> #[]. 5 -> nil. 5 -> #[1]. 5 -> { #[5] }. 5 -> { { 5. #[6] } }. 5 -> { { #[5]. nil } }. 6 -> 7 } do: [ :each |
		self deny: (TesseraRecords isReport: (with value: good value: 5 value: { with value: finding value: each key value: each value })) ]
]
