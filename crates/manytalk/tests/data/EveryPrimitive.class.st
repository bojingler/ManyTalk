"Each primitive as a method of Object, sent to each kind of protected object and with each as an argument (spec §28.2): what reflection shows of it has to
be as before, and the answer is no second one. Every try has a process of its own, which is cancelled where it waits."
Class {
	#name : #EveryPrimitive,
	#superclass : #IdentityObject,
	#instVars : [ 'one', 'two' ],
	#category : 'Every-Primitive'
}

{ #category : #parts }
EveryPrimitive class >> makers [
	"Each answers a new object of its kind, or the one that there is. aScope is the task scope of the try."
	^ {
		[ :scope | [ 3 ] future ].
		[ :scope | Task execute: [ 3 ] ].
		[ :scope | (Task execute: [ 3 ]) cancellation ].
		[ :scope | OwnedRegion create ].
		[ :scope | OwnedRegion create control ].
		[ :scope | OwnedRegion create descriptor ].
		[ :scope | OwnedRegion create control wholeRegionFootprint ].
		[ :scope | SharedRegion create ].
		[ :scope | SharedStorage size: 2 initial: 0 ].
		[ :scope | SharedStorage managedSize: 2 initial: 0 ].
		[ :scope | TransferReceiver new ].
		[ :scope | | region |
			region := OwnedRegion create.
			TransferArgument root: (region allocateDuring: [ Array new: 1 ]) unit: (TransferUnit define: region) ].
		[ :scope | TransferUnit define: OwnedRegion create ].
		[ :scope | TransferResult build: [ Array new: 1 ] ].
		[ :scope | | captured | captured := 7. [ :x | x + captured ] asSafeCallable ].
		[ :scope | | captured | captured := Array new: 1. [ captured ] ].
		[ :scope | [ 5 ] compiledBlock ].
		[ :scope | EveryPrimitive class >> #makers ].
		[ :scope | Processor activeProcess ].
		[ :scope | Processor ].
		[ :scope | thisContext ].
		[ :scope | EveryPrimitive ].
		[ :scope | EveryPrimitive class ].
		[ :scope | Fraction valueDescriptor ].
		[ :scope | (Actor spawn: OrderedCollection) reference ].
		[ :scope | Actor spawn: OrderedCollection ].
		[ :scope | scope ].
		[ :scope | [ 5 ] compiledBlock captureManifest ].
		[ :scope | AllocationDomain ] }
]

{ #category : #parts }
EveryPrimitive class >> fieldsOf: anObject [
	"What reflection reads of it, by number, and how it prints."
	| fields |
	fields := OrderedCollection new.
	1 to: 12 do: [ :i | fields add: ([ anObject instVarAt: i ] on: Error do: [ :e | e return: #none ]) ].
	1 to: 4 do: [ :i | fields add: ([ anObject basicAt: i ] on: Error do: [ :e | e return: #none ]) ].
	^ fields
]

{ #category : #parts }
EveryPrimitive class >> is: before as: after [
	"A number can be a count, and nil a thing that isn't there yet."
	before with: after do: [ :x :y |
		(x == y or: [ (x isKindOf: Number) or: [ x isNil ] ]) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #parts }
EveryPrimitive class >> argumentsWith: other [
	^ {
		{ 1. 9. 3. 4. 5 }.
		{ 1. nil. 1. nil. 1 }.
		{ 2. Array new: 2. 1. 1. 1 }.
		{ other. 1. 1. 1. 1 }.
		{ { 1. 2. 3 }. { 4. 5. 6 }. 1. 1. nil }.
		{ #abc. 3. 4. 5. 6 }.
		{ 1. 2. other. 1. 1 }.
		{ 1. 1. 2. other. 1 }.
		{ [ 3 ]. [ 4 ]. 1. 1. 1 }.
		{ other class. { 1. 2. 3 }. 1. 1. nil } }
]

{ #category : #running }
EveryPrimitive class >> install: aName count: aCount [
	| pattern method |
	pattern := aCount = 0
		ifTrue: [ 'every' , aName ]
		ifFalse: [ (1 to: aCount) inject: '' into: [ :text :i | text , 'every' , aName , i printString , ': a' , i printString , ' ' ] ].
	method := Compiler compile: pattern , ' <primitive: #' , aName , '> ^ #body' in: Object classified: #probes.
	Object addSelector: method selector withMethod: method.
	^ method selector
]

{ #category : #running }
EveryPrimitive class >> asReceiver: aNumber selector: aSelector row: aRow [
	"What is wrong, or nil."
	^ TaskScope run: [ :scope |
		| object other given before answer |
		object := (self makers at: aNumber) value: scope.
		other := (self makers at: aNumber) value: scope.
		given := ((self argumentsWith: other) at: aRow) copyFrom: 1 to: aSelector numArgs.
		before := self fieldsOf: object.
		answer := [ object perform: aSelector withArguments: given ] on: Error do: [ :e | e return: nil ].
		"§28.1: what an activation's blocks share is shown to nobody."
		(Behavior classOf: answer) == VariableEnvironment ifTrue: [ ^ #environment ].
		(self is: before as: (self fieldsOf: object))
			ifFalse: [ #changed ]
			ifTrue: [
				(answer class == object class and: [ answer basicIsProtected and: [
					(({ object. other } , given , before asArray) anySatisfy: [ :each | each == answer ]) not ] ])
						ifTrue: [ #doubled ]
						ifFalse: [ nil ] ] ]
]

{ #category : #running }
EveryPrimitive class >> asArgument: aNumber selector: aSelector row: aRow [
	^ TaskScope run: [ :scope |
		| object before |
		object := (self makers at: aNumber) value: scope.
		before := self fieldsOf: object.
		{ EveryPrimitive new. Array new: 3. ByteBuffer new: 5. EveryPrimitive. Error new. 'abc'. 7 } do: [ :receiver |
			[ receiver
				perform: aSelector
				withArguments: (({ { object. 1. 2. 3. 4 }. { object. object. object. object. object }. { 1. object. 1. 1. 1 }. { 1. 2. object. 1. 1 }. { object. { 1. 2 }. 1. 1. nil }. { object. #abc. 3. 4. 5 } } at: aRow) copyFrom: 1 to: aSelector numArgs) ]
					on: Error
					do: [ :e | e return: nil ] ].
		(self is: before as: (self fieldsOf: object)) ifTrue: [ nil ] ifFalse: [ #argumentChanged ] ]
]

{ #category : #running }
EveryPrimitive class >> asClass: aNumber selector: aSelector row: aRow [
	"An instance of a class of which the runtime alone completes one works, or there is none."
	| class answer |
	class := { SmallInteger. Character. Float. UndefinedObject. True. False } at: aNumber.
	answer := [ class perform: aSelector withArguments: (({ { #() asArray. 1. 1. 1. 1 }. { { 1 }. 1. 1. 1. 1 }. { 1. 1. 1. 1. 1 } } at: aRow) copyFrom: 1 to: aSelector numArgs) ]
		on: Error
		do: [ :e | e return: #none ].
	answer class == class ifFalse: [ ^ nil ].
	^ [
		({ [ answer + 1 - 1 = answer ]. [ (Character value: answer asInteger) == answer ]. [ answer + 1.0 class == Float ]. [ answer == nil ]. [ answer == true ]. [ answer == false ] } at: aNumber) value
			ifTrue: [ nil ]
			ifFalse: [ #noGoodInstance ] ] on: Error do: [ :e | e return: #noGoodInstance ]
]

{ #category : #running }
EveryPrimitive class >> try: aSymbol number: aNumber selector: aSelector row: aRow [
	^ aSymbol == #receiver
		ifTrue: [ self asReceiver: aNumber selector: aSelector row: aRow ]
		ifFalse: [
			aSymbol == #argument
				ifTrue: [ self asArgument: aNumber selector: aSelector row: aRow ]
				ifFalse: [ self asClass: aNumber selector: aSelector row: aRow ] ]
]

{ #category : #running }
EveryPrimitive class >> tryAll: pairs [
	"pairs: { name. number of arguments. whether it is meant to answer another object of the class }. Answers what is wrong, as
	{ name. how. which. row. what }, an empty Array where nothing is."
	| wrong |
	wrong := OrderedCollection new.
	pairs do: [ :pair |
		| selector count told tries tasks |
		count := (pair at: 2) min: 5.
		selector := self install: (pair at: 1) asString count: count.
		tries := OrderedCollection new.
		1 to: self makers size do: [ :i |
			1 to: (count = 0 ifTrue: [ 1 ] ifFalse: [ 10 ]) do: [ :row | tries add: { #receiver. i. row } ].
			1 to: (count = 0 ifTrue: [ 0 ] ifFalse: [ 6 ]) do: [ :row | tries add: { #argument. i. row } ] ].
		1 to: 6 do: [ :i | 1 to: (count = 0 ifTrue: [ 1 ] ifFalse: [ 3 ]) do: [ :row | tries add: { #class. i. row } ] ].
		told := SharedStorage size: tries size initial: nil.
		tasks := (1 to: tries size) collect: [ :i |
			| how which row |
			how := (tries at: i) at: 1.
			which := (tries at: i) at: 2.
			row := (tries at: i) at: 3.
			[ Task execute: [ told at: i put: (EveryPrimitive try: how number: which selector: selector row: row) ] ] on: Error do: [ :e | e return: nil ] ].
		self end: tasks.
		1 to: tries size do: [ :i |
			((told at: i) isNil or: [ (told at: i) == #doubled and: [ pair at: 3 ] ])
				ifFalse: [ wrong add: { pair at: 1 } , (tries at: i) , { told at: i } ] ] ].
	^ wrong asArray
]

{ #category : #running }
EveryPrimitive class >> end: tasks [
	"Wait for them, a moment for all together, and cancel what waits still."
	| until |
	until := SystemClock monotonicMillis + 400.
	tasks do: [ :each |
		each isNil ifFalse: [
			[ each observation isPending and: [ SystemClock monotonicMillis < until ] ] whileTrue: [ Processor yield ].
			each observation isPending ifTrue: [ each cancel ] ] ]
]
