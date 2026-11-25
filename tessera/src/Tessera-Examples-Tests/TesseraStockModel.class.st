"I am the independent sequential reference model of TESSERA §7.2 for the example's stock, in miniature: I know the operations' specification — replenish: adds, sellOneFor: takes one item or is rejected as sold out and ships the order — and nothing of the implementation. replay: takes a log's committed entries in their order, the serial history, and computes for each keyed transition the outcome it must have; mismatches lists every transition whose recorded outcome differs, count and shipped what the history leaves."
Class {
	#name : #TesseraStockModel,
	#superclass : #IdentityObject,
	#instVars : [ 'count', 'shipped', 'mismatches' ],
	#category : 'Tessera-Examples-Tests'
}

{ #category : #'instance creation' }
TesseraStockModel class >> new [
	^ self basicNew setUp
]

{ #category : #replaying }
TesseraStockModel >> check: aTransition [
	| binding selector arguments expected |
	binding := aTransition at: 3.
	selector := TesseraValues valueOf: { 3. (binding at: 3) at: 2 }.
	arguments := ((binding at: 4) collect: [ :each | TesseraValues valueOf: each ]) asArray.
	expected := self expectedOf: selector arguments: arguments.
	expected = (aTransition at: 4) ifFalse: [ mismatches add: { selector. arguments. aTransition at: 4. expected } ]
]

{ #category : #accessing }
TesseraStockModel >> count [
	^ count
]

{ #category : #replaying }
TesseraStockModel >> expectedOf: aSelector arguments: someArguments [
	aSelector = #replenish: ifTrue: [
		count := count + someArguments first.
		^ TesseraRecords result: count ].
	aSelector = #sellOneFor: ifTrue: [
		count < 1 ifTrue: [ ^ TesseraRecords applicationFailure: { #signal. #TesseraSoldOut. 'sold out' } ].
		count := count - 1.
		shipped add: someArguments first.
		^ TesseraRecords result: count ].
	^ { #unknownOperation. aSelector }
]

{ #category : #accessing }
TesseraStockModel >> mismatches [
	^ mismatches asArray
]

{ #category : #replaying }
TesseraStockModel >> replay: someEntries [
	someEntries do: [ :entry | entry type = #mutationCompletion ifTrue: [ self check: (TesseraTce decode: entry payload) ] ].
	^ self mismatches
]

{ #category : #initialization }
TesseraStockModel >> setUp [
	count := 0.
	shipped := OrderedCollection new.
	mismatches := OrderedCollection new
]

{ #category : #accessing }
TesseraStockModel >> shipped [
	^ shipped asArray
]
