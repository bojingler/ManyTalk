"I describe an established escape schema (spec §19.11.2): the exact exception class it serves,
its protected type tag and tag name, the schema version, the delivery mode (#typed
reconstruction or #descriptive conversion), the payload fields with their representation kinds
(§19.11.4: #scalar, #immutableText, #immutableBytes, #completedValue, #survivingReference,
#optional, #boundedSequence; and ADR-016 §3's #projection, which sends the field's object
through its class's ExportProjection into a ProjectedDescription, and #described, which encodes
the same while describers do not exist), the explicit omissions with their reconstruction
defaults, and the causal limit. The image builder rejects any other kind. Schemas are declared as data in the exception class header (#escapeSchema) and
validated and installed by the runtime when the class is loaded; I only describe the result and
can neither create nor change a schema. ExceptionEscapeSchema for: anExceptionClass answers the
description or nil. I am an immutable-content identity object."
Class {
	#name : #ExceptionEscapeSchema,
	#superclass : #IdentityObject,
	#instVars : [ 'exceptionClass', 'tagName', 'version', 'delivery', 'fields', 'omissions', 'causalLimit' ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
ExceptionEscapeSchema class >> new [
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
ExceptionEscapeSchema class >> for: anExceptionClass [
	"The established schema of exactly anExceptionClass (not inherited, §19.11.2), or nil."
	<primitive: #escapeSchemaFor>
	^ nil
]

{ #category : #accessing }
ExceptionEscapeSchema >> exceptionClass [
	^ exceptionClass
]

{ #category : #accessing }
ExceptionEscapeSchema >> tagName [
	^ tagName
]

{ #category : #accessing }
ExceptionEscapeSchema >> version [
	^ version
]

{ #category : #accessing }
ExceptionEscapeSchema >> delivery [
	"#typed or #descriptive"
	^ delivery
]

{ #category : #accessing }
ExceptionEscapeSchema >> fields [
	"The payload fields as a read-only Array of (field Symbol, representation-kind Symbol)
	pairs in header order, as the image builder lays them out (ADR-005)."
	^ fields
]

{ #category : #accessing }
ExceptionEscapeSchema >> omissions [
	"The explicit omissions as a read-only Array of (omitted field Symbol, reconstruction
	default) pairs in header order."
	^ omissions
]

{ #category : #accessing }
ExceptionEscapeSchema >> causalLimit [
	^ causalLimit
]

{ #category : #accessing }
ExceptionEscapeSchema >> tagIdentity [
	"The nominal tag identity of the schema (§19.11.2): the schema object itself, so two schemas
	with the same tagName are distinct tags under == (F-34.3-173) and FailureDescription >> schema
	answers it (ADR-011 F.2)."
	^ self
]

{ #category : #testing }
ExceptionEscapeSchema >> isTyped [
	^ delivery == #typed
]

{ #category : #printing }
ExceptionEscapeSchema >> printOn: aStream [
	aStream nextPutAll: 'ExceptionEscapeSchema('; print: exceptionClass; space; print: tagName; nextPut: $)
]
