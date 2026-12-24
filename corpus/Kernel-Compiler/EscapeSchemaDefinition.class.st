"I am the #escapeSchema declaration of an exception class header as ClassDefinitionReader reads
it (spec §19.11.1; the mirror of mt_syntax::tonel::EscapeSchema): the tag (a Symbol, the schema
identity), the delivery (#typed or #descriptive, or nil), the payload fields as name -> kind
Associations in header order (#code -> #completedValue, #fieldName -> #immutableText), the
omissions as name -> default Associations (#workingObject -> nil), the causal limit (an Integer or
nil), the kind of the resumption value (a Symbol or nil) and the alternatives for the summary of an
offer as name -> alternative Associations (#ledger -> #absent), both for restart offers (§19.12), and
the keys the reader does not interpret, kept as data (extra: key -> datum Associations).
A reader's description, not the established schema: the boot plan and classDefine validate the
declaration (field kinds, every stored instance variable accounted for) when the class is
established; ExceptionEscapeSchema for: answers the established one. A value whose collections are
read-only Arrays."
Class {
	#name : #EscapeSchemaDefinition,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #tag, #delivery, #fields, #omitting, #causalLimit, #resumption, #summary, #extra ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
EscapeSchemaDefinition class >> tag: aSymbol delivery: aDeliveryOrNil fields: fieldPairs omitting: omissionPairs causalLimit: anIntegerOrNil resumption: aKindOrNil summary: alternativePairs extra: extraPairs [
	^ self basicNew
		setTag: aSymbol
			delivery: aDeliveryOrNil
			fields: fieldPairs asArray asReadOnlyCopy
			omitting: omissionPairs asArray asReadOnlyCopy
			causalLimit: anIntegerOrNil
			resumption: aKindOrNil
			summary: alternativePairs asArray asReadOnlyCopy
			extra: extraPairs asArray asReadOnlyCopy;
		complete
]

{ #category : #initialization }
EscapeSchemaDefinition >> setTag: aSymbol delivery: aDeliveryOrNil fields: fieldPairs omitting: omissionPairs causalLimit: anIntegerOrNil resumption: aKindOrNil summary: alternativePairs extra: extraPairs [
	tag := aSymbol.
	delivery := aDeliveryOrNil.
	fields := fieldPairs.
	omitting := omissionPairs.
	causalLimit := anIntegerOrNil.
	resumption := aKindOrNil.
	summary := alternativePairs.
	extra := extraPairs
]

{ #category : #accessing }
EscapeSchemaDefinition >> tag [
	^ tag
]

{ #category : #accessing }
EscapeSchemaDefinition >> delivery [
	^ delivery
]

{ #category : #accessing }
EscapeSchemaDefinition >> fields [
	"name -> kind Associations in header order, a read-only Array."
	^ fields
]

{ #category : #accessing }
EscapeSchemaDefinition >> omitting [
	"name -> default Associations in header order, a read-only Array."
	^ omitting
]

{ #category : #accessing }
EscapeSchemaDefinition >> causalLimit [
	^ causalLimit
]

{ #category : #accessing }
EscapeSchemaDefinition >> resumption [
	"The kind of the resumption value (§19.12.2), or nil."
	^ resumption
]

{ #category : #accessing }
EscapeSchemaDefinition >> summary [
	"name -> alternative Associations in header order, a read-only Array (§19.12.3)."
	^ summary
]

{ #category : #accessing }
EscapeSchemaDefinition >> extra [
	"The uninterpreted keys as key -> datum Associations, a read-only Array."
	^ extra
]

{ #category : #accessing }
EscapeSchemaDefinition >> fieldNames [
	^ fields collect: [ :each | each key ]
]

{ #category : #accessing }
EscapeSchemaDefinition >> kindOf: aFieldName [
	"The declared kind of a payload field, or nil."
	| pair |
	pair := fields detect: [ :each | each key == aFieldName ] ifNone: [ nil ].
	^ pair isNil ifTrue: [ nil ] ifFalse: [ pair value ]
]

{ #category : #printing }
EscapeSchemaDefinition >> printOn: aStream [
	aStream nextPutAll: 'EscapeSchemaDefinition('; print: tag; nextPut: $)
]
