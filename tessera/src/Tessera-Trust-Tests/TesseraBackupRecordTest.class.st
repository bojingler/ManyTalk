"TesseraBackupRecord, the description of a backup (BKUP; TESSERA §6.5.5; TM9's slice 9a2): what is refused as malformed, and the examples that the reference program of edition 18 encoded for the approved formats, whose records of types 4, 11 and 15 the port's own must equal byte for byte."
Class {
	#name : #TesseraBackupRecordTest,
	#superclass : #TestCase,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #fixtures }
TesseraBackupRecordTest >> bytesOf: aHexString [
	^ ByteArray withAll: ((1 to: aHexString size by: 2) collect: [ :i |
		(('0123456789abcdef' indexOf: (aHexString at: i)) - 1) * 16 + ('0123456789abcdef' indexOf: (aHexString at: i + 1)) - 1 ]) asArray
]

{ #category : #fixtures }
TesseraBackupRecordTest >> digest: aByte [
	^ ByteArray withAll: ((1 to: 48) collect: [ :i | aByte ]) asArray
]

{ #category : #fixtures }
TesseraBackupRecordTest >> example [
	"The example of the approved formats: group 3 of lineage 1 with its home 7, the entries 101 and 102."
	^ TesseraBackupRecord fromBytes: (self bytesOf: '8a1832014a4d542d50302d312d76374c6465706c6f796d656e742d310103821864048218660581850701186419013a583065a1a90bbeb8238514c8c94f89519beed67acc7a40e2fe7a7513b7c92390862ef71912474f1fe4a10650dfd2cf0d89af58307ac406f71d32a40a0ef4c9e8f3b7c0318314e834c2ec3bfb3543458ce676992f9a21c6879e23c4675b88a000d02cd577')
]

{ #category : #fixtures }
TesseraBackupRecordTest >> from: aBase to: aPosition homes: someHomes [
	^ TesseraBackupRecord suite: 1 profile: 'MT-P0-1-v7' deployment: 'deployment-1' utf8Encoded lineage: 1 group: 4 base: aBase position: aPosition homes: someHomes entriesDigest: (self digest: 7)
]

{ #category : #fixtures }
TesseraBackupRecordTest >> refusalOf: aBlock [
	^ [ aBlock value. nil ] on: TesseraTrustRefused do: [ :e | e return: e messageText ]
]

{ #category : #tests }
TesseraBackupRecordTest >> testABackupIsItsBytes [
	"What was given is read back, and the digest is H of the whole description, so that another copy, entry or position is another backup."
	| homes backup other |
	homes := { { 7. 1. 12. 30. self digest: 1 }. { 7. 2. 12. 31. self digest: 2 }. { 9. 1. 10. 4. self digest: 3 } }.
	backup := self from: { 10. 2 } to: { 15. 3 } homes: homes.
	self assert: backup lineage equals: 1.
	self assert: backup group equals: 4.
	self assert: backup deployment equals: 'deployment-1' utf8Encoded.
	self assert: backup base equals: { 10. 2 }.
	self assert: backup position equals: { 15. 3 }.
	self assert: backup homes equals: homes.
	self assert: (TesseraBackupRecord fromBytes: backup bytes) equals: backup.
	self assert: backup digest equals: (TesseraSha384 digestOf: backup bytes).
	other := self from: { 10. 2 } to: { 15. 3 } homes: (homes collect: [ :each | { each first. each at: 2. each at: 3. each at: 4. self digest: 1 } ]) asArray.
	self assert: other digest ~= backup digest
]

{ #category : #tests }
TesseraBackupRecordTest >> testMalformedBackupsAreRefused [
	"Each for its own reason, which the words name."
	| home |
	home := [ :id :timeline :cut | { id. timeline. cut. 5. self digest: 1 } ].
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 9. 2 } homes: #() ]) equals: 'malformed: a backup that ends before it begins'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 11. 1 } homes: #() ]) equals: 'malformed: a backup that ends before it begins'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 10. 3 } homes: #() ]) equals: 'malformed: a backup that ends before it begins'.
	self assert: (self refusalOf: [ self from: { 10. 0 } to: { 11. 1 } homes: #() ]) equals: 'malformed: a backup without its two positions'.
	self assert: (self refusalOf: [ self from: { 0. 0 } to: { 11 } homes: #() ]) equals: 'malformed: a backup without its two positions'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 15. 2 } homes: { home value: 9 value: 1 value: 12. home value: 7 value: 1 value: 12 } ]) equals: 'malformed: homes of a backup not ascending, or one twice in one timeline'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 15. 2 } homes: { home value: 7 value: 1 value: 12. home value: 7 value: 1 value: 13 } ]) equals: 'malformed: homes of a backup not ascending, or one twice in one timeline'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 15. 2 } homes: { home value: 7 value: 1 value: 9 } ]) equals: 'malformed: a home cut outside the backup'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 15. 2 } homes: { home value: 7 value: 1 value: 16 } ]) equals: 'malformed: a home cut outside the backup'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 15. 2 } homes: { { 7. 1. 12. 5. ByteArray new: 47 } } ]) equals: 'malformed: a backup with a home that is none'.
	self assert: (self refusalOf: [ TesseraBackupRecord fromBytes: (TesseraTce encode: { 51. 1 }) ]) equals: 'malformed: no record of a backup'.
	self assert: (self refusalOf: [ TesseraBackupRecord fromBytes: (ByteArray withAll: #(1 2 3) asArray) ]) equals: 'malformed: no record of a backup'.
	self assert: (self refusalOf: [ self from: { 10. 2 } to: { 15. 2 } homes: { home value: 7 value: 1 value: 10. home value: 7 value: 2 value: 15 } ]) isNil
]

{ #category : #tests }
TesseraBackupRecordTest >> testTheApprovedExamples [
	"The records that carry a backup's digest and the fences, as the reference program encoded them: a replica's word (type 11), the authority's registration for group 4 of lineage 2 (type 15), and its statement of the fences before and after lineage 2 is in service (type 4)."
	| backup word registration signer |
	backup := self example.
	self assert: (backup homes collect: [ :each | (each copyFrom: 1 to: 4) asArray ]) asArray equals: { { 7. 1. 100. 314 } }.
	self assert: { backup lineage. backup group. backup base. backup position } equals: { 1. 3. { 100. 4 }. { 102. 5 } }.
	word := TesseraTce decode: (self bytesOf: '89182c014c6465706c6f796d656e742d31010b58301eb6a63e0bc3ef5fabd1b75d6dff96f276866570bc5551a21f7b9249a45bd6593c148b500bdb3b1979444275d09d5ffa83f6f6038207015830f258c78afa3202f18d8857e6d8e7baeb07099784005bb37ef568596b9c8b4b937a4756ba14cce9dff3a433373e78754c').
	self assert: word last equals: backup digest.
	registration := self bytesOf: '89182c014c6465706c6f796d656e742d31020f5830b042ffabf6c795ea0858f74f94bba95125b5776e08d6891188ad7ea69b28585f375afdda8883cbb123486e5f87ca80fd83f6f604820702840103821866055830f258c78afa3202f18d8857e6d8e7baeb07099784005bb37ef568596b9c8b4b937a4756ba14cce9dff3a433373e78754c'.
	signer := (TesseraTce decode: registration) at: 6.
	self
		assert: (TesseraTce encode: (TesseraTrustRecords statementSuite: 1 deployment: 'deployment-1' utf8Encoded lineage: 2 type: 15 signer: signer subject: { nil. nil. 4 } fence: { 7. 2 } body: { backup lineage. backup group. backup position. backup digest }))
		equals: registration.
	self
		assert: (TesseraTce encode: (TesseraTrustRecords statementSuite: 1 deployment: 'deployment-1' utf8Encoded lineage: 2 type: 4 signer: signer subject: { nil. nil. nil } fence: { 2. 1040 } body: { { { 1. 1. 1040 } }. 0 }))
		equals: (self bytesOf: '89182c014c6465706c6f796d656e742d3102045830b042ffabf6c795ea0858f74f94bba95125b5776e08d6891188ad7ea69b28585f375afdda8883cbb123486e5f87ca80fd83f6f6f68202190410828183010119041000').
	self
		assert: (TesseraTce encode: (TesseraTrustRecords statementSuite: 1 deployment: 'deployment-1' utf8Encoded lineage: 2 type: 4 signer: signer subject: { nil. nil. nil } fence: { 2. 1040 } body: { { { 1. 1. 1040 } }. 1 }))
		equals: (self bytesOf: '89182c014c6465706c6f796d656e742d3102045830b042ffabf6c795ea0858f74f94bba95125b5776e08d6891188ad7ea69b28585f375afdda8883cbb123486e5f87ca80fd83f6f6f68202190410828183010119041001')
]
