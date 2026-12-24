"I describe an established export projection (ADR-016 §3): a declarative description of the
instances of a class — identity or value — that the trusted failure encoder produces with raw
slot reads when a failure field declared #projection (or #described) crosses a boundary. A class
declares me as data in its header, like an escape schema (ADR-004):

	#exportProjection : { #fields : { #source : #immutableText, #errors : #projection }, #limits : { #depth : 32, #nodes : 20000, #bytes : 1048576 } }

The image builder validates the declaration completely when it establishes the class: no key but
#fields and #limits, every field an instance variable named once, every kind one of the
representation kinds of ExceptionEscapeSchema plus #projection and #described, every limit one
of #depth (1..64), #nodes, #bytes and #sequenceLength, named once and positive. #nodes counts the
descriptions, the encoded fields and elements and the fields of the values among them; #bytes the
contents of the texts, byte sequences, characters and numbers, a number's bits, eight to a byte.
Each distinct value counts once, however often it occurs and however it was built (§1.4). A rejected
declaration establishes nothing. I am then an immutable descriptor whose identity is the
projection's fresh nominal tag (tagIdentity): retained with my class, saved with the image, never
changed by method replacement.

The kernel collections and streams have built-in projections that the encoder provides (kernel
names the extraction): Array (#indexed), OrderedCollection (#ordered), Set and IdentitySet
(#set), Dictionary and IdentityDictionary (#dictionary: their associations), StringBuilder
(#text), ByteBuffer (#bytes), ReadStream, WriteStream and ReadWriteStream (#stream). Applications
never describe kernel layouts, and a kernel class cannot declare a projection of its own.
Interval needs none: it is a reference-free value and crosses as itself.

ExportProjection for: aClass answers the class's own projection or nil; describing: aClass the
one that describes its instances — its own or the nearest superclass's; the encoder marks a
description through a superclass's projection #inherited and does not read the subclass's own
fields. I describe; I never preserve identity, aliasing or the original class (§19.5), and the
encoder sends no message to the described object (§19.11.5). It reads the described object as the
execution that fails sees it: inside a transaction — at its abort boundary, or in a
FailureDescription of: it runs — the storage of a region-0 or shared region's object in the
attempt's view, the attempt's own tentative writes first and every other read joining its read set,
a read that cannot be made consistent retrying the transaction instead of exporting (ADR-019 L.3);
outside a transaction the committed values. I am a read-only identity object created by the
runtime only."
Class {
	#name : #ExportProjection,
	#superclass : #IdentityObject,
	#instVars : [ 'projectedClass', 'version', 'fields', 'kernel', 'depthLimit', 'nodeLimit', 'byteLimit', 'sequenceLimit' ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
ExportProjection class >> new [
	"Projections are established from class headers by the runtime, never created directly."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
ExportProjection class >> for: aClass [
	"The projection established by exactly aClass (its header's #exportProjection, or the
	built-in one of a kernel collection or stream), or nil."
	<primitive: #exportProjectionFor>
	^ nil
]

{ #category : #'instance creation' }
ExportProjection class >> describing: aClass [
	"The projection that describes instances of aClass: its own or the nearest superclass's (a
	description through a superclass's projection is marked #inherited), or nil when no class of
	the chain has one (the description is then marked #noProjection)."
	| var class |
	class := aClass.
	[ class isNil ] whileFalse: [
		(self for: class) ifNotNil: [ :projection | ^ projection ].
		class := class superclass ].
	^ nil
]

{ #category : #accessing }
ExportProjection >> projectedClass [
	"The class that established the projection."
	^ projectedClass
]

{ #category : #accessing }
ExportProjection >> version [
	^ version
]

{ #category : #accessing }
ExportProjection >> fields [
	"The described fields as a read-only Array of (field Symbol, representation-kind Symbol)
	pairs in header order; empty for a kernel projection."
	^ fields
]

{ #category : #accessing }
ExportProjection >> fieldNames [
	^ fields collect: [ :pair | pair at: 1 ]
]

{ #category : #accessing }
ExportProjection >> kernel [
	"The built-in extraction of a kernel projection (#indexed, #ordered, #set, #dictionary,
	#text, #bytes, #stream), or nil for a declared one."
	^ kernel
]

{ #category : #accessing }
ExportProjection >> limits [
	"The declared limits as Associations in the order #depth, #nodes, #bytes, #sequenceLength;
	an undeclared one is absent and the export's reporting limit applies to it. A declared limit
	is itself capped by the export's (§19.8)."
	| result |
	result := OrderedCollection new.
	depthLimit ifNotNil: [ :limit | result add: #depth -> limit ].
	nodeLimit ifNotNil: [ :limit | result add: #nodes -> limit ].
	byteLimit ifNotNil: [ :limit | result add: #bytes -> limit ].
	sequenceLimit ifNotNil: [ :limit | result add: #sequenceLength -> limit ].
	^ result asArray
]

{ #category : #accessing }
ExportProjection >> tagIdentity [
	"The nominal tag identity of the projection: the receiver itself, so two projections are the
	same tag only when they are the same object (as ExceptionEscapeSchema >> tagIdentity), and
	ProjectedDescription >> projection answers it."
	^ self
]

{ #category : #testing }
ExportProjection >> isKernel [
	^ kernel notNil
]

{ #category : #printing }
ExportProjection >> printOn: aStream [
	aStream nextPutAll: 'ExportProjection('; print: projectedClass.
	kernel ifNotNil: [ :extraction | aStream nextPutAll: ' kernel '; print: extraction ].
	aStream nextPut: $)
]
