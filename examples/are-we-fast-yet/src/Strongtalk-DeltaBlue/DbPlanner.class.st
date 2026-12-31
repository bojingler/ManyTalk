"The DeltaBlue algorithm, on the class side. A plan is a list of constraints which, executed in order, carries a
change through all variables that depend on it. CurrentMark, one for each process, is the last mark given: a
variable with the current mark has been met in the current walk.
Ported from Planner.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #DbPlanner,
	#superclass : #IdentityObject,
	#classVars : [ 'local CurrentMark := 1' ],
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #'adding and removing' }
DbPlanner class >> incrementalAdd: aConstraint [
	"Try to satisfy aConstraint, and bring the graph up to date. It may take the place of a weaker constraint on its
	output, which is then tried in another way, and so on, until a variable is reached that no constraint determined,
	or a constraint that is too weak for each of its ways. The mark keeps this from going round in a circle."
	| mark var overridden |
	mark := self newMark.
	overridden := aConstraint satisfy: mark.
	[ overridden isNil ] whileFalse: [ overridden := overridden satisfy: mark ]
]

{ #category : #'adding and removing' }
DbPlanner class >> incrementalRemove: aConstraint [
	"Take back aConstraint, which is satisfied, and bring the graph up to date. Constraints downstream that could not
	be satisfied until now are tried again, the strongest first."
	| out unsatisfied |
	out := aConstraint output.
	aConstraint markUnsatisfied.
	aConstraint removeFromGraph.
	unsatisfied := self removePropagateFrom: out.
	unsatisfied forEach: [ :each | self incrementalAdd: each ]
]

{ #category : #planning }
DbPlanner class >> extractPlanFromConstraints: constraints [
	"Answer a plan that begins at the outputs of constraints, usually those through which values come in."
	| sources |
	sources := SomVector new.
	constraints do: [ :each |
		(each isInput and: [ each isSatisfied ]) ifTrue: [ sources append: each ] ].
	^ self makePlan: sources
]

{ #category : #planning }
DbPlanner class >> makePlan: sources [
	"Answer a plan that begins with sources, which are all satisfied. A constraint can follow when its inputs are
	known: computed earlier in the plan, constant while the plan runs (stay), or determined by no constraint."
	| mark plan todo |
	mark := self newMark.
	plan := DbPlan new.
	todo := sources.
	[ todo isEmpty ] whileFalse: [
		| constraint |
		constraint := todo removeFirst.
		(constraint output mark ~= mark and: [ constraint inputsKnown: mark ]) ifTrue: [
			plan append: constraint.
			constraint output mark: mark.
			self addConstraintsConsuming: constraint output to: todo ] ].
	^ plan
]

{ #category : #planning }
DbPlanner class >> propagateFrom: aVariable [
	"aVariable has changed: carry its value downstream."
	| todo |
	todo := SomVector new.
	self addConstraintsConsuming: aVariable to: todo.
	[ todo isEmpty ] whileFalse: [
		| constraint |
		constraint := todo removeFirst.
		constraint execute.
		self addConstraintsConsuming: constraint output to: todo ]
]

{ #category : #private }
DbPlanner class >> addConstraintsConsuming: aVariable to: aVector [
	| determining |
	determining := aVariable determinedBy.
	aVariable constraints forEach: [ :each |
		(each == determining or: [ each isSatisfied not ]) ifFalse: [ aVector append: each ] ]
]

{ #category : #private }
DbPlanner class >> addPropagate: aConstraint mark: mark [
	"Compute again the walkabout strength and the stay flag of every variable downstream of aConstraint, and the
	values that stay. Answer false, and remove aConstraint, if that leads round to one of its own inputs: those have
	the mark."
	| todo |
	todo := SomVector with: aConstraint.
	[ todo isEmpty ] whileFalse: [
		| each |
		each := todo removeFirst.
		each output mark = mark ifTrue: [
			self incrementalRemove: aConstraint.
			^ false ].
		each recalculate.
		self addConstraintsConsuming: each output to: todo ].
	^ true
]

{ #category : #private }
DbPlanner class >> constraintsConsuming: aVariable do: aBlock [
	| determining |
	determining := aVariable determinedBy.
	aVariable constraints forEach: [ :each |
		(each == determining or: [ each isSatisfied not ]) ifFalse: [ aBlock value: each ] ]
]

{ #category : #private }
DbPlanner class >> newMark [
	"Answer a mark never used before. 0 means unmarked."
	CurrentMark := CurrentMark + 1.
	^ CurrentMark
]

{ #category : #private }
DbPlanner class >> removePropagateFrom: out [
	"Compute again the walkabout strengths and the stay flags of all variables downstream of out. Answer the
	unsatisfied constraints that were met, the strongest first."
	| unsatisfied todo |
	unsatisfied := SomVector new.
	out determinedBy: nil.
	out walkStrength: DbStrength absoluteWeakest.
	out stay: true.
	todo := SomVector with: out.
	[ todo isEmpty ] whileFalse: [
		| variable |
		variable := todo removeFirst.
		variable constraints forEach: [ :each |
			each isSatisfied ifFalse: [ unsatisfied append: each ] ].
		self constraintsConsuming: variable do: [ :each |
			each recalculate.
			todo append: each output ] ].
	unsatisfied sort: [ :one :other | one strength stronger: other strength ].
	^ unsatisfied
]

{ #category : #benchmarks }
DbPlanner class >> chainTest: n [
	"A chain of n constraints of equality. Change its ends with a strength that wins over the stay constraint at the
	last variable (case 1), and with one that doesn't (case 2)."
	| variables constraints |
	variables := SomVector new: n + 1.
	0 to: n do: [ :i | variables append: DbVariable new ].
	constraints := SomVector new: n.
	1 to: n do: [ :i |
		constraints append: ((variables at: i) requireEquals: (variables at: i + 1)) ].
	(variables at: n + 1) strongDefaultStay.
	self change: (variables at: 1) to: 17 strength: #preferred times: 20.
	self check: variables value: 17.
	(variables at: 1) setValue: 123 strength: #strongPreferred.
	self check: variables value: 123.
	(variables at: n + 1) setValue: 321 strength: #strongPreferred.
	self check: variables value: 321.
	self change: (variables at: 1) strength: #default times: 20.
	(variables at: 1) setValue: 1230 strength: #weakDefault.
	(variables at: n + 1) setValue: 3210 strength: #weakDefault.
	self check: variables value: 321.
	constraints forEach: [ :each | each release ].
	variables forEach: [ :each | each release ]
]

{ #category : #benchmarks }
DbPlanner class >> projectionTest: n [
	"Two sets of n variables, dst = src * scale + offset. Change a variable on either side, the scale and the offset."
	| constraints sources targets scale offset |
	constraints := SomVector new.
	sources := SomVector new: n.
	targets := SomVector new: n.
	scale := DbVariable value: 10.
	offset := DbVariable value: 1000.
	1 to: n do: [ :i |
		| src dst |
		src := DbVariable value: i.
		dst := DbVariable value: i.
		sources append: src.
		targets append: dst.
		constraints append: src defaultStay.
		constraints append: (DbScaleConstraint
			var: src
			var: scale
			var: offset
			var: dst
			strength: #required) ].
	self change: (sources at: n) to: 17 strength: #preferred times: 10.
	self check: sources and: targets last: 17 scale: 10 offset: 1000.
	self change: (targets at: n) to: 1050 strength: #preferred times: 10.
	self check: sources and: targets last: 5 scale: 10 offset: 1000.
	self change: scale to: 5 strength: #preferred times: 10.
	self check: sources and: targets last: 5 scale: 5 offset: 1000.
	self change: offset to: 2000 strength: #preferred times: 10.
	self check: sources and: targets last: 5 scale: 5 offset: 2000.
	constraints forEach: [ :each | each release ]
]

{ #category : #benchmarks }
DbPlanner class >> change: aVariable to: aValue strength: strengthSymbol times: count [
	"Let aVariable be changed from outside for a while: make a plan, and run it count times with the new value."
	| editConstraint plan |
	editConstraint := DbEditConstraint var: aVariable strength: strengthSymbol.
	plan := self extractPlanFromConstraints: (Array with: editConstraint).
	count timesRepeat: [
		aVariable value: aValue.
		plan execute ].
	editConstraint destroyConstraint
]

{ #category : #benchmarks }
DbPlanner class >> change: aVariable strength: strengthSymbol times: count [
	"As change:to:strength:times:, for a strength that is too weak: the plan is empty, and the value stays."
	| editConstraint plan |
	editConstraint := DbEditConstraint var: aVariable strength: strengthSymbol.
	plan := self extractPlanFromConstraints: (Array with: editConstraint).
	plan isEmpty ifFalse: [ self error: 'A constraint won over a stronger one' ].
	count timesRepeat: [ plan execute ].
	editConstraint destroyConstraint
]

{ #category : #checking }
DbPlanner class >> check: variables value: aValue [
	variables forEach: [ :each |
		each value = aValue ifFalse: [ self error: 'The chain test has a wrong result' ] ]
]

{ #category : #checking }
DbPlanner class >> check: sources and: targets last: aValue scale: scale offset: offset [
	"The sources still have their numbers, all but the last one, and each target follows from its source."
	| n |
	n := sources size.
	1 to: n do: [ :i |
		| expected |
		expected := i = n ifTrue: [ aValue ] ifFalse: [ i ].
		((sources at: i) value = expected
			and: [ (targets at: i) value = (expected * scale + offset) ])
			ifFalse: [ self error: 'The projection test has a wrong result' ] ]
]
