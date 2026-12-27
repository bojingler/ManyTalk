"I am the description of an object that crossed a restricted boundary through an export
projection (ADR-016 §3): what the trusted encoder produced, with raw slot reads under the failing
execution's read authority, for a failure field declared #projection (or #described) — never the
object itself, its identity, its aliasing or its class (§19.5). Typed reconstruction installs me
in that field; descriptive delivery lists me among the FailureDescription's fields.

I carry the projection that produced my fields (projection: its identity is the nominal tag,
ExportProjection >> tagIdentity), the safe class name of the described object (className), the
described field names with their encoded values (fieldNames, fieldValues, fieldAt:ifAbsent:,
fields), and explicit marks: #truncated with its reason (#depth, #nodes, #bytes or
#sequenceLength: truncationReason), #cycle (a reference back to an object on the current path,
not described again), #unreadable (the failing execution may not read the object), #noProjection
(neither its class nor a superclass declares one) and #inherited (described through a
superclass's projection; the subclass's own fields were not read). A description with one of the
first four marks and no fields records the class name only. A shared identity object is described
again at each occurrence: no aliasing crosses.

A field value is encoded as itself when it is admissible as a value for the recipient — an
immediate, nil, a reference-free value (ADR-016 §2), a completed value whose identity references
pass — and fits the projection's limits, capped by the export's. Otherwise it is described through
its own class's projection, recursively. A number too large for the limits is replaced as a whole
by a description #truncated with #bytes, never shortened (§1.4). The kernel projections list a collection's logical
elements (fieldAt: #elements), a dictionary's associations (#associations, Associations of
encoded keys and values), a builder's text or bytes (#contents) with #size, a stream's
#collection, #position and #readLimit.

I am a value (§1.3): read-only, completed by the encoder, compared by my fields (the projection
and the two Arrays contribute their identity, §1.4). I am created by the runtime only. I cross a further
boundary as I am. Where a failure leaves the transaction around the closed child that made me, the encoder
makes another description of the same object. It says the same, and what the first held as a reference that does
not survive there is described now, within the limits of the projection that names it."
Class {
	#name : #ProjectedDescription,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #projection, #className, #fieldNames, #fieldValues, #marks, #truncation ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
ProjectedDescription class >> new [
	"Descriptions are produced by the trusted encoder, never created directly."
	^ self shouldNotImplement
]

{ #category : #private }
ProjectedDescription class >> markNames [
	"The marks in the order of their bits (mt_core::layout::projected_description)."
	^ #(#truncated #cycle #unreadable #noProjection #inherited)
]

{ #category : #vocabulary }
ProjectedDescription class >> kernelFieldNames [
	"The fields the kernel projections list (the encoder interns them from here, so describing
	allocates no Symbol)."
	^ #(#size #elements #associations #contents #collection #position #readLimit)
]

{ #category : #vocabulary }
ProjectedDescription class >> truncationReasons [
	"The limits a description can be cut by: the reasons truncationReason answers."
	^ #(#depth #nodes #bytes #sequenceLength)
]

{ #category : #accessing }
ProjectedDescription >> projection [
	"The ExportProjection whose fields I list (the nominal tag of the description), or nil when I
	list no fields."
	^ projection
]

{ #category : #accessing }
ProjectedDescription >> className [
	"The class name of the described object, a Symbol: its safe class name, not its class."
	^ className
]

{ #category : #accessing }
ProjectedDescription >> fieldNames [
	"The described fields in projection order (Symbols)."
	^ fieldNames ifNil: [ Array new: 0 ]
]

{ #category : #accessing }
ProjectedDescription >> fieldValues [
	"The encoded values, parallel to fieldNames."
	^ fieldValues ifNil: [ Array new: 0 ]
]

{ #category : #accessing }
ProjectedDescription >> fields [
	"The described fields as Associations (name -> encoded value), in projection order."
	^ (1 to: self fieldNames size) collect: [ :index |
		(fieldNames at: index) -> (fieldValues at: index) ]
]

{ #category : #accessing }
ProjectedDescription >> fieldAt: aSymbol ifAbsent: aBlock [
	"The encoded value of the field aSymbol, or the value of aBlock when it was not described
	(not declared, truncated, or the description lists no fields)."
	fieldNames ifNil: [ ^ aBlock value ].
	1 to: fieldNames size do: [ :index |
		(fieldNames at: index) == aSymbol ifTrue: [ ^ fieldValues at: index ] ].
	^ aBlock value
]

{ #category : #accessing }
ProjectedDescription >> fieldAt: aSymbol [
	^ self fieldAt: aSymbol ifAbsent: [ KeyNotFound signalFor: aSymbol ]
]

{ #category : #accessing }
ProjectedDescription >> marks [
	"The marks as Symbols: #truncated, #cycle, #unreadable, #noProjection, #inherited."
	| result |
	result := OrderedCollection new.
	self class markNames doWithIndex: [ :name :index |
		(marks bitAnd: (1 bitShift: index - 1)) = 0 ifFalse: [ result add: name ] ].
	^ result asArray
]

{ #category : #testing }
ProjectedDescription >> includesMark: aSymbol [
	^ self marks includes: aSymbol
]

{ #category : #testing }
ProjectedDescription >> isTruncated [
	^ (marks bitAnd: 1) = 1
]

{ #category : #accessing }
ProjectedDescription >> truncationReason [
	"#depth, #nodes, #bytes or #sequenceLength when truncated, else nil."
	^ truncation
]

{ #category : #testing }
ProjectedDescription >> isCycle [
	^ (marks bitAnd: 2) = 2
]

{ #category : #testing }
ProjectedDescription >> isUnreadable [
	^ (marks bitAnd: 4) = 4
]

{ #category : #testing }
ProjectedDescription >> hasNoProjection [
	^ (marks bitAnd: 8) = 8
]

{ #category : #testing }
ProjectedDescription >> isInherited [
	^ (marks bitAnd: 16) = 16
]

{ #category : #printing }
ProjectedDescription >> printOn: aStream [
	self isReadOnly ifFalse: [ ^ super printOn: aStream ].
	aStream nextPutAll: 'a ProjectedDescription('; nextPutAll: className.
	self marks do: [ :mark | aStream space; print: mark ].
	truncation ifNotNil: [ :reason | aStream nextPutAll: ' by '; print: reason ].
	aStream nextPut: $)
]
