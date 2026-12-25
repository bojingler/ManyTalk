"The size of values at boundaries and in failure descriptions (§1.4 'Shared components', §19.3,
§19.8, §19.11.9; rows F-34.3-360 to F-34.3-366). A size limit applies to the representation size: each
distinct representation counts once, whatever paths reach it and however it was built, and a number
counts its bits. ConformanceMeasured declares the limits, #nodes 13 and #bytes 100, for the
description of an object in a #projection field; the limits of a whole payload are the encoder's
(65536 nodes, 16 MiB). Every export is made three times: by FailureDescription of:, at the abort
boundary of a transaction that built the failure, and at the settlement of a child."
Class {
	#name : #ConformanceValueSizeTest,
	#superclass : #TestCase,
	#category : 'Conformance-Schemas'
}

{ #category : #fixture }
ConformanceValueSizeTest class >> shared: anInteger from: aLeaf [
	"aLeaf below anInteger levels, each a pair of the level below with itself."
	| var level |
	level := aLeaf.
	anInteger timesRepeat: [ level := ConformancePoint x: level y: level ].
	^ level
]

{ #category : #fixture }
ConformanceValueSizeTest class >> apart: anInteger from: aLeaf [
	"The same value, every component built for itself."
	anInteger = 0 ifTrue: [ ^ aLeaf reversed reversed ].
	^ ConformancePoint
		x: (self apart: anInteger - 1 from: aLeaf)
		y: (self apart: anInteger - 1 from: aLeaf)
]

{ #category : #fixture }
ConformanceValueSizeTest class >> chain: anInteger [
	"anInteger pairs that are all different: two nodes each."
	^ (1 to: anInteger) inject: nil into: [ :rest :each | ConformancePoint x: each y: rest ]
]

{ #category : #fixture }
ConformanceValueSizeTest >> exportsOf: aFailureBlock do: aBlock [
	"Evaluate aBlock with each failure that an export of the one aFailureBlock answers delivers: the
	description's reconstruction, and what arrives from a transaction and from a child."
	| source |
	source := aFailureBlock asSafeCallable.
	aBlock value: (FailureDescription of: source value) reconstruct.
	aBlock value: ([ Transaction atomic: [ source value signal ] ]
		on: ConformanceMeasuredFailure
		do: [ :e | e return: e ]).
	aBlock value: ([ [ source value signal ] future value ]
		on: ConformanceMeasuredFailure
		do: [ :e | e return: e ])
]

{ #category : #tests }
ConformanceValueSizeTest >> testASharedValueCrossesAndIsExportedIntact [
	<conforms: 'F-34.3-360'>
	"Sixty-four levels, each pairing the level below with itself. With the class Object at the bottom
	the value holds an identity reference, which a boundary has to look for; with a text it holds
	none."
	{ 'leaf'. Object } do: [ :leaf |
		| value description var delivered |
		value := ConformanceValueSizeTest shared: 64 from: leaf.
		self assert: [ value ] future value == value.
		self assert: [ ConformanceValueSizeTest shared: 64 from: leaf ] future value == value.
		self assert: ((SharedStorage size: 1 initial: value) at: 1) == value.
		description := FailureDescription of: (ConformanceMeasuredFailure payload: value).
		self assert: description isTyped.
		self deny: description isTruncated.
		self deny: description isOmitted.
		self assert: (description fieldAt: #payload ifAbsent: [ nil ]) == value.
		delivered := 0.
		self
			exportsOf: [ ConformanceMeasuredFailure payload: (ConformanceValueSizeTest shared: 64 from: leaf) ]
			do: [ :failure |
				self assert: failure payload == value.
				self assert: 7 equals: failure code.
				delivered := delivered + 1 ].
		"In a projected position too."
		self
			exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceValueSizeTest shared: 64 from: leaf) ]
			do: [ :failure |
				self assert: failure measured == value.
				delivered := delivered + 1 ].
		self assert: 6 equals: delivered ]
]

{ #category : #tests }
ConformanceValueSizeTest >> testEqualValuesAreExportedAlikeHoweverTheyWereBuilt [
	<conforms: 'F-34.3-361'>
	<conforms: 'F-34.3-362'>
	"Four levels have eight nodes, as many as the limit leaves, and thirty where every component was
	built for itself. Five have ten."
	self assert: (ConformanceValueSizeTest shared: 4 from: 'leaf') == (ConformanceValueSizeTest apart: 4 from: 'leaf').
	#(#shared:from: #apart:from:) do: [ :selector |
		self
			exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceMeasured
					first: (ConformanceValueSizeTest perform: selector with: 4 with: 'leaf')
					second: nil) ]
			do: [ :failure |
				self deny: failure measured isTruncated.
				self assert: (failure measured fieldAt: #first) == (ConformanceValueSizeTest shared: 4 from: 'leaf') ].
		self
			exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceMeasured
					first: (ConformanceValueSizeTest perform: selector with: 5 with: 'leaf')
					second: nil) ]
			do: [ :failure |
				| first |
				first := failure measured fieldAt: #first.
				self assert: first class == ProjectedDescription.
				self assert: first isTruncated.
				self assert: first truncationReason == #nodes.
				self assert: first className == #ConformancePoint.
				self assert: first fieldNames isEmpty ] ]
]

{ #category : #tests }
ConformanceValueSizeTest >> testAPayloadCountsEqualComponentsOnce [
	<conforms: 'F-34.3-363'>
	"Two fields of eight nodes each, for which the limit leaves eight: the second value adds none
	where it is the first one, built again, and does not fit where it is another."
	self
		exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceMeasured
				first: (ConformanceValueSizeTest apart: 4 from: 'leaf')
				second: (ConformanceValueSizeTest apart: 4 from: 'leaf')) ]
		do: [ :failure |
			self assert: (failure measured fieldAt: #first) == (ConformanceValueSizeTest shared: 4 from: 'leaf').
			self assert: (failure measured fieldAt: #second) == (failure measured fieldAt: #first) ].
	self
		exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceMeasured
				first: (ConformanceValueSizeTest apart: 4 from: 'leaf')
				second: (ConformanceValueSizeTest apart: 4 from: 'other')) ]
		do: [ :failure |
			self assert: (failure measured fieldAt: #first) == (ConformanceValueSizeTest shared: 4 from: 'leaf').
			self assert: (failure measured fieldAt: #second) isTruncated.
			self assert: (failure measured fieldAt: #second) truncationReason == #nodes ]
]

{ #category : #tests }
ConformanceValueSizeTest >> testAPayloadBeyondTheEncodersLimitsIsMarked [
	"66000 nodes in a #completedValue field, which the 65536 of a payload do not admit: the failure is
	delivered as a description that says so, whether the transaction built the value or found it
	(§19.8, §19.11.6)."
	| found described |
	found := ConformanceValueSizeTest chain: 33000.
	described := FailureDescription of: (ConformanceMeasuredFailure payload: found).
	self assert: described isDescriptive.
	self assert: described isTruncated.
	self assert: described isOmitted.
	self assert: #absent equals: (described fieldAt: #payload ifAbsent: [ #absent ]).
	self assert: 7 equals: (described fieldAt: #code ifAbsent: [ nil ]).
	{ [ found ]. [ ConformanceValueSizeTest chain: 33000 ] } do: [ :source |
		| caught |
		caught := [ Transaction atomic: [ (ConformanceMeasuredFailure payload: source value) signal ] ]
			on: TransactionFailure
			do: [ :e | e return: e description ].
		self assert: caught isTruncated.
		self assert: caught isOmitted.
		self assert: 7 equals: (caught fieldAt: #code ifAbsent: [ nil ]) ].
	self assert: (FailureDescription of: (ConformanceMeasuredFailure payload: (ConformanceValueSizeTest chain: 32000))) isTyped
]

{ #category : #numbers }
ConformanceValueSizeTest >> assert: aNumberBlock takes: anInteger [
	"The number that aNumberBlock answers takes anInteger bytes: it is exported intact beside a filler
	that leaves as many of the hundred, and replaced as a whole beside one that leaves one less."
	| source number |
	source := aNumberBlock asSafeCallable.
	number := source value.
	self
		exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceMeasured number: source value beside: 100 - anInteger) ]
		do: [ :failure |
			self deny: failure measured isTruncated.
			self assert: (failure measured fieldAt: #number) == number ].
	self
		exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceMeasured number: source value beside: 101 - anInteger) ]
		do: [ :failure |
			| replaced |
			replaced := failure measured fieldAt: #number.
			self assert: replaced class == ProjectedDescription.
			self assert: replaced isTruncated.
			self assert: replaced truncationReason == #bytes.
			self assert: replaced className == number class name asSymbol.
			self assert: replaced fieldNames isEmpty ]
]

{ #category : #tests }
ConformanceValueSizeTest >> testANumberCountsItsBits [
	<conforms: 'F-34.3-364'>
	<conforms: 'F-34.3-365'>
	"§1.4's table: the bits of an integer's magnitude; those of the numerator and the denominator of a
	fraction, and of the scale of a scaled decimal besides; sixty-four for every floating-point
	value."
	self assert: [ (1 bitShift: 800) - 1 ] takes: 100.
	self assert: [ 1 - (1 bitShift: 800) ] takes: 100.
	self assert: [ 1 bitShift: 791 ] takes: 99.
	self assert: [ 1 bitShift: 792 ] takes: 100.
	self assert: [ 0 ] takes: 1.
	self assert: [ -255 ] takes: 1.
	self assert: [ 256 ] takes: 2.
	"One bit above, 799 and 800 below."
	self assert: [ 1 / (1 bitShift: 798) ] takes: 100.
	self assert: [ 3 / (1 bitShift: 790) ] takes: 100.
	"One bit above, 789 below, ten for the scale 800."
	self assert: [ 1 / (1 bitShift: 788) asScaledDecimal: 800 ] takes: 100.
	{ 0.0. 1.5. -0.1. 1.0e300. Float infinity. Float nan } do: [ :float | self assert: [ float ] takes: 8 ].
	"Beyond the limit without any filler."
	{ [ 1 bitShift: 800 ]. [ 1 / (1 bitShift: 800) ]. [ 1 / (1 bitShift: 800) asScaledDecimal: 800 ] } do: [ :each | | source |
		source := each asSafeCallable.
		self
			exportsOf: [ ConformanceMeasuredFailure measured: (ConformanceMeasured number: source value beside: 0) ]
			do: [ :failure |
				self assert: (failure measured fieldAt: #number) isTruncated.
				self assert: (failure measured fieldAt: #number) truncationReason == #bytes ] ]
]

{ #category : #tests }
ConformanceValueSizeTest >> testIntegersCountAlikeHoweverTheyWereComputed [
	<conforms: 'F-34.3-366'>
	"One integer computed directly and, equal to it, one from integers six times as long."
	self assert: ((1 bitShift: 800) - 1) == ((1 bitShift: 4800) - (1 bitShift: 4000) // (1 bitShift: 4000)).
	self assert: [ (1 bitShift: 800) - 1 ] takes: 100.
	self assert: [ (1 bitShift: 4800) - (1 bitShift: 4000) // (1 bitShift: 4000) ] takes: 100.
	"A small one too, whose intermediates are large."
	self assert: [ (1 bitShift: 4000) + 255 - (1 bitShift: 4000) ] takes: 1
]
