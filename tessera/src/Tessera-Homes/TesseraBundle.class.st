"I am a supplier's answer to a fetch (TESSERA §1.2 rules 4 and 5; TM5's slice 5b2), made by a replica of the fetched object's home from its applied committed prefix (TesseraHome answerFetch:), a value that crosses to the stager. kind is one of three. #declined: the replica cannot answer — the OID is not of its home, or its applied state is older than the fetch's least revision —, and states nothing. #nothingPublished: nothing is published under the OID in the timeline at the replica's revision, which shows that the supplier answers and nothing more; it has no signed form (edition 16 R9.3) and is received on a secure channel from the supplier itself. #objects: items, edition 16's items of a statement of staged objects and facts (R9.3, type 14), in ascending order of OID — [1, oid, publishedAt, H(TCE(OBJ))] an immutable object sent, [2, oid, publishedAt] a mutable root, of which nothing is sent, [3, oid, publishedAt, size] an immutable root that does not fit the fetch's limit, or a fetch of limit zero, of which nothing is sent —; members, the canonical OBJ bytes of every object sent, root first and then breadth-first; omitted, every OID a member references that is not sent, in ascending order — another home's object, or one past the limit; and completed, whether every object of the root's closure was sent (no omission, and the root sent). lineage, timeline, home and revision are what the answer speaks of: the recovery lineage, timeline and home of the supplier's applied state and the home revision it stands at (the statement's fence). statement, nil until a machine signs the answer (signedBy:group:suite:), is the signed STMT of type 14 over the items: subject [timeline, home, group], fence [5, revision], body [count, H(TCE(items))] (itemsDigest); credential is the signed credential of the machine that signed it, which travels with the reply and is verified on arrival, as a peer presents its certificate on a secure channel (§1.2 rule 5, 'Evidence awaiting verification': a credential is not evidence awaiting verification; TM5's slice 5b3). The stager checks the items against the statement's body before it uses any of them, and each member against its item's digest (TesseraHome verifiedBundle:staging:fetch:)."
Class {
	#name : #TesseraBundle,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #lineage, #timeline, #home, #revision, #items, #members, #omitted, #completed, #statement, #credential ],
	#equalityKey : [ #kind, #lineage, #timeline, #home, #revision, #items, #members, #omitted, #completed, #statement, #credential ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraBundle class >> declinedAt: aRevision lineage: aLineage timeline: aTimeline home: aHome [
	^ self basicNew
		setKind: #declined lineage: aLineage timeline: aTimeline home: aHome revision: aRevision items: #() members: #() omitted: #() completed: false statement: nil;
		complete
]

{ #category : #'instance creation' }
TesseraBundle class >> items: someItems members: someBytes omitted: someOids completed: aBoolean revision: aRevision lineage: aLineage timeline: aTimeline home: aHome [
	"someItems in ascending order of OID, someBytes root first and breadth-first, someOids in ascending order (TesseraHome answerFetch:)."
	^ self basicNew
		setKind: #objects lineage: aLineage timeline: aTimeline home: aHome revision: aRevision
		items: (someItems asArray collect: [ :each | each asArray asReadOnlyCopy ]) asReadOnlyCopy
		members: someBytes asArray asReadOnlyCopy
		omitted: someOids asArray asReadOnlyCopy
		completed: aBoolean
		statement: nil;
		complete
]

{ #category : #'instance creation' }
TesseraBundle class >> nothingPublishedAt: aRevision lineage: aLineage timeline: aTimeline home: aHome [
	^ self basicNew
		setKind: #nothingPublished lineage: aLineage timeline: aTimeline home: aHome revision: aRevision items: #() members: #() omitted: #() completed: false statement: nil;
		complete
]

{ #category : #testing }
TesseraBundle >> hasObjects [
	^ kind = #objects
]

{ #category : #accessing }
TesseraBundle >> home [
	^ home
]

{ #category : #testing }
TesseraBundle >> isComplete [
	"Whether every object of the root's closure was sent: the root, and nothing omitted."
	^ completed
]

{ #category : #testing }
TesseraBundle >> isDeclined [
	^ kind = #declined
]

{ #category : #testing }
TesseraBundle >> isNothingPublished [
	^ kind = #nothingPublished
]

{ #category : #accessing }
TesseraBundle >> items [
	^ items
]

{ #category : #statements }
TesseraBundle >> itemsDigest [
	"H(TCE(items)), the second element of a type-14 statement's body (edition 16 R9.3)."
	^ TesseraSha384 digestOf: (TesseraTce encode: items)
]

{ #category : #accessing }
TesseraBundle >> kind [
	^ kind
]

{ #category : #accessing }
TesseraBundle >> lineage [
	^ lineage
]

{ #category : #accessing }
TesseraBundle >> members [
	^ members
]

{ #category : #accessing }
TesseraBundle >> omitted [
	^ omitted
]

{ #category : #accessing }
TesseraBundle >> revision [
	^ revision
]

{ #category : #initialization }
TesseraBundle >> setKind: aKind lineage: aLineage timeline: aTimeline home: aHome revision: aRevision items: someItems members: someBytes omitted: someOids completed: aBoolean statement: someStatementBytes [
	kind := aKind.
	lineage := aLineage.
	timeline := aTimeline.
	home := aHome.
	revision := aRevision.
	items := someItems.
	members := someBytes.
	omitted := someOids.
	completed := aBoolean.
	statement := someStatementBytes
]

{ #category : #statements }
TesseraBundle >> signedBy: aCredential group: aGroupNumber suite: aSuite [
	"signedBy:group:suite:key: under the machine's first key pair (TesseraTrustSuite keyNameOfMachine:): for the open suite TS-0, which signs nothing and looks for no key, in a simulated world and in tests."
	^ self signedBy: aCredential group: aGroupNumber suite: aSuite key: (TesseraTrustSuite keyNameOfMachine: aCredential machineId)
]

{ #category : #accessing }
TesseraBundle >> stagedBytes [
	"What the members count toward a fetch's limit and the staged-byte bound: each its encoded size plus the profile's fact charge (§1.2 rules 5 and 6)."
	^ members inject: 0 into: [ :sum :each | sum + each size + TesseraProfile factCharge ]
]

{ #category : #accessing }
TesseraBundle >> statement [
	"The signed STMT of type 14 over the items, or nil until a machine signs the answer."
	^ statement
]

{ #category : #statements }
TesseraBundle >> statementRecordBy: aCredential group: aGroupNumber suite: aSuite [
	"The STMT of type 14 a machine whose credential is aCredential, a replica of group aGroupNumber (role [1, group]), makes of these items: subject [timeline, home, group], fence [5, revision], body [count, H(TCE(items))] (edition 16 R9.3, TS-STMT-03's form)."
	kind = #objects ifFalse: [ ^ TesseraEncodingError new signal: 'only an answer with objects has a signed form' ].
	^ TesseraTrustRecords
		statementSuite: aSuite suiteNumber
		deployment: aCredential deployment
		lineage: lineage
		type: 14
		signer: aCredential identity
		subject: { timeline. home. aGroupNumber }
		fence: { 5. revision }
		body: { items size. self itemsDigest }
]

{ #category : #accessing }
TesseraBundle >> timeline [
	^ timeline
]

{ #category : #statements }
TesseraBundle >> basicCopyWithStatement: someBytes credential: someCredentialBytes [
	^ self class basicNew
		setKind: kind lineage: lineage timeline: timeline home: home revision: revision items: items members: members omitted: omitted completed: completed statement: someBytes;
		setCredential: someCredentialBytes;
		complete
]

{ #category : #accessing }
TesseraBundle >> credential [
	"The signed credential of the machine that signed the statement, or nil."
	^ credential
]

{ #category : #initialization }
TesseraBundle >> setCredential: someBytes [
	credential := someBytes
]

{ #category : #statements }
TesseraBundle >> signedBy: aCredential group: aGroupNumber suite: aSuite key: aKeyName [
	"A copy of this answer with its statement, signed under aSuite as the machine of aCredential by its private key named aKeyName (statementRecordBy:group:suite:), and with that credential's signed form, which travels with the reply (§1.2 rule 5; TM5's slice 5b3)."
	^ self
		basicCopyWithStatement: (aSuite signRecord: (self statementRecordBy: aCredential group: aGroupNumber suite: aSuite) key: aKeyName)
		credential: aCredential signed
]
