"I describe the definition of a class at run time, or a new version of one, for PackageManager
(ADR-021 C.3, C.5; the browser's code.defineClass, D.1) — the class-side twin of MethodSave: the
package it is created into, the Tonel header text of the definition (what Kernel-Compiler's
ClassDefinitionReader parses into its ClassDefinition value, the model the classifier of C.4
compares with the existing class), the class comment, whether the definition is a new version of
an existing class (newVersion, §28.6.2) and the sources of its methods (methods: a read-only Array
of { side. source. category } triples, each side #instance or #class), all compiled before
anything is installed. Declared by slice WS-C8.1 so the value hierarchy of CodeChange is complete
— ADR-021 C.1 names this change ClassDefinition, the name Kernel-Compiler's model carries since
WS-B6.1, so the change is a ClassSave —; applied since slice WS-C8.2 in the manager's turn over
WS-A11.1's primitives classDefine, classSeal and classBind: a package the registry holds (never
the kernel's), the header read by ClassDefinitionReader (its own #package, if any, the same), a
name bound to no class for a new class — or, with newVersion, to the class whose new version I
define, its methods recompiled from their sources and mine replacing those of their selectors —,
every method compiled before anything is defined; the reply carries D.1's { name, kind, version,
epoch } (PackageManager's comment has the sequence). I am a value of Symbols, Strings, a Boolean
and read-only Arrays of them, which crosses every boundary as data (the Arrays keep me from the
reference-free mark of ADR-016 §2)."
Class {
	#name : #ClassSave,
	#superclass : #CodeChange,
	#kind : #value,
	#fields : [ #package, #definition, #comment, #newVersion, #methods ],
	#category : 'System'
}

{ #category : #'instance creation' }
ClassSave class >> package: aPackageName definition: aHeaderString comment: aStringOrNil newVersion: aBoolean methods: aCollectionOfTriples [
	"The definition aHeaderString describes, in the package aPackageName names, with aStringOrNil
	as the class comment, as a new version when aBoolean, with the methods aCollectionOfTriples
	gives as { side. source. category } Arrays."
	(aPackageName isSymbol or: [ aPackageName isString ]) ifFalse: [ ^ InvalidArgument signal: 'a class is defined into a package named by a Symbol' ].
	aHeaderString isString ifFalse: [ ^ InvalidArgument signal: 'a class definition is its Tonel header text, a String' ].
	(aBoolean == true or: [ aBoolean == false ]) ifFalse: [ ^ InvalidArgument signal: 'newVersion is a Boolean' ].
	aCollectionOfTriples do: [ :each |
		(each size = 3
			and: [ (#(#instance #class) includes: (each at: 1))
			and: [ (each at: 2) isString
			and: [ (each at: 3) isNil or: [ (each at: 3) isString ] ] ] ])
			ifFalse: [ ^ InvalidArgument signal: 'a method of a class definition is { side. source. category }: the side #instance or #class, the source a String, the category a Symbol or nil' ] ].
	^ self basicNew
		setPackage: aPackageName asSymbol
		definition: aHeaderString
		comment: aStringOrNil
		newVersion: aBoolean
		methods: (aCollectionOfTriples asArray collect: [ :each | each asArray asReadOnlyCopy ]) asReadOnlyCopy;
		complete
]

{ #category : #'instance creation' }
ClassSave class >> package: aPackageName definition: aHeaderString comment: aStringOrNil [
	"A definition without methods, not a new version."
	^ self package: aPackageName definition: aHeaderString comment: aStringOrNil newVersion: false methods: #()
]

{ #category : #initialization }
ClassSave >> setPackage: aPackageName definition: aHeaderString comment: aStringOrNil newVersion: aBoolean methods: anArray [
	package := aPackageName.
	definition := aHeaderString.
	comment := aStringOrNil.
	newVersion := aBoolean.
	methods := anArray
]

{ #category : #accessing }
ClassSave >> kind [
	^ #classSave
]

{ #category : #accessing }
ClassSave >> package [
	"The name of the package the class is created into."
	^ package
]

{ #category : #accessing }
ClassSave >> definition [
	"The Tonel header text of the class."
	^ definition
]

{ #category : #accessing }
ClassSave >> comment [
	"The class comment, or nil."
	^ comment
]

{ #category : #accessing }
ClassSave >> newVersion [
	"Whether the definition is a new version of an existing class (§28.6.2)."
	^ newVersion
]

{ #category : #accessing }
ClassSave >> methods [
	"The methods to install with the class: a read-only Array of { side. source. category }."
	^ methods
]

{ #category : #applying }
ClassSave >> applyIn: aPackageManager [
	^ aPackageManager applyClassSave: self
]
