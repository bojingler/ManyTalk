"The names of the variables of a node's stored classes, from one start to the next (TesseraStoredClasses)."
Class {
	#name : #TesseraStoredClassesTest,
	#superclass : #TestCase,
	#instVars : [ 'disk' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraStoredClassesTest >> setUp [
	super setUp.
	disk := TesseraStoppingDisk empty
]

{ #category : #helpers }
TesseraStoredClassesTest >> start: someForms [
	"nil where a node starts with these classes, { name. names } each, or why not."
	^ [ TesseraStoredClasses check: ((someForms collect: [ :each | { each first utf8Encoded. (each last collect: [ :name | name utf8Encoded ]) asArray } ]) asArray) on: disk.
		nil ] on: TesseraEncodingError do: [ :e | e return: e messageText ]
]

{ #category : #tests }
TesseraStoredClassesTest >> testVariablesInAnotherOrderAreRefused [
	| bytes told |
	self assert: (self start: { { 'Crate'. #('label' 'count') }. { 'Shop'. #() } }) isNil.
	bytes := disk bytesOf: 'classes'.
	self assert: (self start: { { 'Crate'. #('label' 'count') } }) isNil.
	told := self start: { { 'Crate'. #('count' 'label') } }.
	self assert: (told beginsWith: 'the class Crate has the instance variables (count label), and this node has stored its objects with (label count)') description: told.
	self assert: (self start: { { 'Crate'. #('label' 'stock') } }) notNil description: 'another name'.
	self assert: (disk bytesOf: 'classes') = bytes description: 'nothing is written where nothing is new, nor by a start that is refused'.
	disk changesLeft: 0.
	self assert: (self start: { { 'Crate'. #('label' 'count') }. { 'Shop'. #() } }) isNil description: 'a start that brings nothing new needs no room'
]

{ #category : #tests }
TesseraStoredClassesTest >> testAStartWithAWrongClassBarsNobody [
	"One variable more: the node ends as it reads the first object, which is not said here. The class as it was starts again, and another order is refused as before, that of the wrong class too."
	self start: { { 'Crate'. #('label' 'count') } }.
	self assert: (self start: { { 'Crate'. #('colour' 'label' 'count') } }) isNil.
	self assert: (self start: { { 'Crate'. #('label' 'count') } }) isNil.
	self assert: (self start: { { 'Crate'. #('count' 'label') } }) notNil.
	self assert: (self start: { { 'Crate'. #('label' 'count' 'colour') } }) notNil
]

{ #category : #tests }
TesseraStoredClassesTest >> testAFileThatDoesNotReadIsTold [
	| bytes |
	self start: { { 'Crate'. #('label' 'count') } }.
	bytes := disk bytesOf: 'classes'.
	disk replace: 'classes' bytes: (bytes copyFrom: 1 to: bytes size - 1).
	self assert: ((self start: { { 'Crate'. #('label' 'count') } }) beginsWith: 'the file classes in the data directory is damaged').
	disk replace: 'classes' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 2. #() })).
	self assert: ((self start: { { 'Crate'. #('label' 'count') } }) beginsWith: 'the file classes in the data directory is damaged').
	disk delete: 'classes'.
	self assert: (self start: { { 'Crate'. #('count' 'label') } }) isNil
]

{ #category : #tests }
TesseraStoredClassesTest >> testTheClassesOfEveryHomeAreLookedAt [
	"With the variables of their superclasses, the root's class among them."
	| configuration known |
	configuration := [ :root :names | TesseraHomeConfiguration
		home: 1 timeline: 1 group: 'group-1' utf8Encoded root: root classes: names serials: #(1 10) manifest: #[1] credential: #[2] floor: #[3] ].
	TesseraStoredClasses checkClassesOf: { configuration value: #TesseraShopFixture value: #(#TesseraItemFixture). configuration value: #TesseraStock value: #(#TesseraStock #TesseraCountedFixture) } on: disk.
	known := TesseraStoredClasses knownOn: disk.
	self assert: ((known keys asArray collect: [ :each | each utf8Decoded ]) sorted: [ :a :b | a <= b ]) asArray equals: { 'TesseraCountedFixture'. 'TesseraItemFixture'. 'TesseraShopFixture'. 'TesseraStock' }.
	self assert: ((known at: 'TesseraCountedFixture' utf8Encoded) first collect: [ :each | each utf8Decoded ]) asArray equals: { 'aisle'. 'shelf'. 'asked' }.
	self assert: ((known at: 'TesseraItemFixture' utf8Encoded) first collect: [ :each | each utf8Decoded ]) asArray equals: { 'label'. 'count' }
]
