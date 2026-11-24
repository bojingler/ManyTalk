"I am a home's answer (TESSERA §1.4, ""One meaning per response""; §2.3). The authoritative kinds: #committed and #rejected (outcome the canonical bytes of the RES or REJ record, receipt those of the RCPT, revision the home revision of the completion), #requestIdConflict, #unrecorded (to a status lookup, at the revision of its observation). The non-authoritative #notAdmitted (text the reason: SessionUnverified, AllocationExhausted, LimitExceeded(transitionBytes), …), which says that this delivery proposed nothing. Refusals before acceptance: #malformed, #unauthorized. To a strict query: #read (outcome a RES, revision that of its observation), #mutationRequiresRequest, #unavailable, #queryFailed (outcome the REJ it would have recorded). result, reason and detail decode the outcome for the caller."
Class {
	#name : #TesseraResponse,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #outcome, #receipt, #revision, #text ],
	#equalityKey : [ #kind, #outcome, #receipt, #revision, #text ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraResponse class >> committed: outcomeBytes receipt: receiptBytes revision: aRevision [
	^ self kind: #committed outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> conflict [
	^ self kind: #requestIdConflict outcome: nil receipt: nil revision: nil text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> kind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString [
	^ self basicNew setKind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString; complete
]

{ #category : #'instance creation' }
TesseraResponse class >> malformed: aString [
	^ self kind: #malformed outcome: nil receipt: nil revision: nil text: aString
]

{ #category : #'instance creation' }
TesseraResponse class >> mutationRequiresRequest [
	^ self kind: #mutationRequiresRequest outcome: nil receipt: nil revision: nil text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> notAdmitted: aReason [
	^ self kind: #notAdmitted outcome: nil receipt: nil revision: nil text: aReason
]

{ #category : #'instance creation' }
TesseraResponse class >> queryFailed: outcomeBytes [
	^ self kind: #queryFailed outcome: outcomeBytes receipt: nil revision: nil text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> read: outcomeBytes revision: aRevision [
	^ self kind: #read outcome: outcomeBytes receipt: nil revision: aRevision text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> rejected: outcomeBytes receipt: receiptBytes revision: aRevision [
	^ self kind: #rejected outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: nil
]

{ #category : #'instance creation' }
TesseraResponse class >> unauthorized: aString [
	^ self kind: #unauthorized outcome: nil receipt: nil revision: nil text: aString
]

{ #category : #'instance creation' }
TesseraResponse class >> unavailable: aReason [
	^ self kind: #unavailable outcome: nil receipt: nil revision: nil text: aReason
]

{ #category : #'instance creation' }
TesseraResponse class >> unrecorded: aRevision [
	^ self kind: #unrecorded outcome: nil receipt: nil revision: aRevision text: nil
]

{ #category : #decoding }
TesseraResponse >> detail [
	^ TesseraValues valueOf: (self outcomeRecord at: 3)
]

{ #category : #testing }
TesseraResponse >> isCommitted [
	^ kind == #committed
]

{ #category : #testing }
TesseraResponse >> isRejected [
	^ kind == #rejected
]

{ #category : #accessing }
TesseraResponse >> kind [
	^ kind
]

{ #category : #accessing }
TesseraResponse >> outcome [
	^ outcome
]

{ #category : #decoding }
TesseraResponse >> outcomeRecord [
	^ outcome ifNotNil: [ :bytes | TesseraTce decode: bytes ]
]

{ #category : #printing }
TesseraResponse >> printOn: aStream [
	aStream nextPutAll: 'a TesseraResponse '; print: kind.
	revision ifNotNil: [ aStream nextPutAll: ' at revision '; print: revision ].
	text ifNotNil: [ aStream nextPutAll: ' '; print: text ]
]

{ #category : #decoding }
TesseraResponse >> reason [
	"The reason of a REJ (R7), 1 to 11."
	^ self outcomeRecord at: 2
]

{ #category : #accessing }
TesseraResponse >> receipt [
	^ receipt
]

{ #category : #decoding }
TesseraResponse >> receiptRecord [
	^ receipt ifNotNil: [ :bytes | TesseraTce decode: bytes ]
]

{ #category : #decoding }
TesseraResponse >> result [
	"The value of a RES (edition 16 R7): a live reference is a TesseraQualifiedReference."
	^ TesseraValues valueOf: (self outcomeRecord at: 4)
]

{ #category : #accessing }
TesseraResponse >> revision [
	^ revision
]

{ #category : #initialization }
TesseraResponse >> setKind: aSymbol outcome: outcomeBytes receipt: receiptBytes revision: aRevision text: aString [
	kind := aSymbol.
	outcome := outcomeBytes.
	receipt := receiptBytes.
	revision := aRevision.
	text := aString
]

{ #category : #accessing }
TesseraResponse >> text [
	^ text
]
