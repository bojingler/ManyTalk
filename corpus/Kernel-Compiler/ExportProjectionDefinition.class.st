"I am the #exportProjection declaration of a class header as ClassDefinitionReader reads it (ADR-016
§3, ADR-004's amendment; the mirror of mt_syntax::tonel::ExportProjectionDecl): the described fields
as name -> kind Associations in header order (#source -> #immutableText, #errors -> #projection),
the limits as name -> Integer Associations (#depth -> 32, #nodes -> 20000) and the keys the reader
does not interpret (extra). The reader checks the shape — a dictionary with #fields, integer
limits —; the image builder and classDefine validate the declaration completely when the class is
established (ADR-016's validator: fields that are instance variables, known kinds, known limits).
A value whose collections are read-only Arrays."
Class {
	#name : #ExportProjectionDefinition,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #fields, #limits, #extra ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
ExportProjectionDefinition class >> fields: fieldPairs limits: limitPairs extra: extraPairs [
	^ self basicNew
		setFields: fieldPairs asArray asReadOnlyCopy limits: limitPairs asArray asReadOnlyCopy extra: extraPairs asArray asReadOnlyCopy;
		complete
]

{ #category : #initialization }
ExportProjectionDefinition >> setFields: fieldPairs limits: limitPairs extra: extraPairs [
	fields := fieldPairs.
	limits := limitPairs.
	extra := extraPairs
]

{ #category : #accessing }
ExportProjectionDefinition >> fields [
	"name -> kind Associations in header order, a read-only Array."
	^ fields
]

{ #category : #accessing }
ExportProjectionDefinition >> limits [
	"name -> Integer Associations in header order, a read-only Array."
	^ limits
]

{ #category : #accessing }
ExportProjectionDefinition >> extra [
	"The uninterpreted keys as key -> datum Associations, a read-only Array."
	^ extra
]

{ #category : #printing }
ExportProjectionDefinition >> printOn: aStream [
	aStream nextPutAll: 'ExportProjectionDefinition('; print: fields size; nextPutAll: ' fields)'
]
