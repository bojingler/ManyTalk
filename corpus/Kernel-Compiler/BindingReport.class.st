"I am BindingRules' analysis of one declared temporary (ADR-012 §2; ADR-021 B.1), the mirror of
mt_compiler::bindings::TemporaryReport with the Declaration the walker fills: the name, the span
of the name in its declaration (declarationStart, declarationEnd — the key the code generator
looks a temporary up by), the declaration form (#plain, #var or #initialised), whether the
temporary is read anywhere, and the verdict — #cell (a mutable lexical cell: a var declaration, a
plain temporary under #classic, or a primitive's error variable), #bound (an assign-once binding
bound by the assignment statement whose span statementStart..statementEnd gives), #initialised
(an initialised binding) or #violation, with the unsignalled PolicyError in violation. While the
walk runs I collect the events of my temporary — each a read-only Array { kind. start. end.
nested } with the kind #read, #assignmentStatement or #assignmentExpression and nested true for
an event inside a block nested in my declaring scope — together with the facts the verdict needs:
candidate (a plain temporary subject to the rule), boundAt (where an initialiser ends),
followsInitialiser (the misparse hint) and frame (the scope nesting depth that declares me). An
identity object of the analysis, never crossing a boundary."
Class {
	#name : #BindingReport,
	#superclass : #IdentityObject,
	#instVars : [ 'name', 'declarationStart', 'declarationEnd', 'form', 'candidate', 'boundAt', 'followsInitialiser', 'frame', 'events', 'read', 'verdict', 'statementStart', 'statementEnd', 'violation' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
BindingReport class >> name: aSymbol declarationStart: aStart declarationEnd: anEnd form: aForm candidate: aBoolean boundAt: anOffsetOrNil followsInitialiser: aFlag frame: anInteger [
	^ self new setName: aSymbol declarationStart: aStart declarationEnd: anEnd form: aForm candidate: aBoolean boundAt: anOffsetOrNil followsInitialiser: aFlag frame: anInteger
]

{ #category : #initialization }
BindingReport >> setName: aSymbol declarationStart: aStart declarationEnd: anEnd form: aForm candidate: aBoolean boundAt: anOffsetOrNil followsInitialiser: aFlag frame: anInteger [
	name := aSymbol.
	declarationStart := aStart.
	declarationEnd := anEnd.
	form := aForm.
	candidate := aBoolean.
	boundAt := anOffsetOrNil.
	followsInitialiser := aFlag.
	frame := anInteger.
	events := OrderedCollection new.
	read := false
]

{ #category : #accessing }
BindingReport >> name [
	^ name
]

{ #category : #accessing }
BindingReport >> declarationStart [
	"The byte offset of the name in the declaration (the key BindingRules verdictOf: uses)."
	^ declarationStart
]

{ #category : #accessing }
BindingReport >> declarationEnd [
	^ declarationEnd
]

{ #category : #accessing }
BindingReport >> form [
	"#plain, #var or #initialised (DeclarationForm)."
	^ form
]

{ #category : #accessing }
BindingReport >> frame [
	"The scope nesting depth of the declaring scope."
	^ frame
]

{ #category : #accessing }
BindingReport >> read [
	"Whether the temporary is read anywhere."
	^ read
]

{ #category : #accessing }
BindingReport >> verdict [
	"#cell, #bound, #initialised or #violation."
	^ verdict
]

{ #category : #accessing }
BindingReport >> statementStart [
	"The start of the binding statement of a #bound temporary, nil otherwise."
	^ statementStart
]

{ #category : #accessing }
BindingReport >> statementEnd [
	^ statementEnd
]

{ #category : #accessing }
BindingReport >> violation [
	"The unsignalled PolicyError of a #violation verdict, nil otherwise."
	^ violation
]

{ #category : #testing }
BindingReport >> isBinding [
	"Whether the temporary compiles to an immutable binding slot (Verdict::is_binding)."
	^ verdict == #bound or: [ verdict == #initialised ]
]

{ #category : #testing }
BindingReport >> isBoundByStatement [
	^ verdict == #bound
]

{ #category : #testing }
BindingReport >> isViolation [
	^ verdict == #violation
]

{ #category : #recording }
BindingReport >> recordEvent: aKind start: aStart end: anEnd nested: aBoolean [
	"One read or assignment of the temporary (Walker::record)."
	aKind == #read ifTrue: [ read := true ].
	events add: (Array with: aKind with: aStart with: anEnd with: aBoolean) asReadOnlyCopy
]

{ #category : #deciding }
BindingReport >> decideIn: aSource [
	"Decide the verdict from the recorded events (bindings::verdict), the messages word for word
	the Rust compiler's; a violation is an unsignalled PolicyError about aSource."
	| sorted assignments reads |
	sorted := events asArray sorted: [ :a :b | (a at: 2) < (b at: 2) or: [ (a at: 2) = (b at: 2) and: [ (a at: 3) <= (b at: 3) ] ] ].
	assignments := sorted select: [ :each | (each at: 1) ~~ #read ].
	reads := sorted select: [ :each | (each at: 1) == #read ].
	form == #var ifTrue: [ ^ verdict := #cell ].
	(form == #plain and: [ candidate not ]) ifTrue: [ ^ verdict := #cell ].
	form == #initialised ifTrue: [ ^ self decideInitialised: assignments reads: reads in: aSource ].
	^ self decidePlain: assignments reads: reads in: aSource
]

{ #category : #deciding }
BindingReport >> decideInitialised: assignments reads: reads in: aSource [
	| limit early |
	assignments isEmpty ifFalse: [
		| assignment |
		assignment := assignments first.
		^ (assignment at: 4)
			ifTrue: [
				self violate: #assignmentInsideBlock
					problem: '`' , name asString , '` is an initialised binding and cannot be assigned, here inside a block (ADR-012 §2): declare `| var ' , name asString , ' |` and assign it in a statement'
					start: (assignment at: 2) end: (assignment at: 3) in: aSource ]
			ifFalse: [
				self violate: #reassignedBinding
					problem: '`' , name asString , '` is an initialised binding and cannot be assigned (ADR-012 §2): declare `| var ' , name asString , ' |` and assign it in a statement'
					start: (assignment at: 2) end: (assignment at: 3) in: aSource ] ].
	limit := boundAt isNil ifTrue: [ declarationEnd ] ifFalse: [ boundAt ].
	early := reads detect: [ :each | (each at: 2) < limit ] ifNone: [ nil ].
	early isNil ifFalse: [ ^ self earlyRead: early initialised: true in: aSource ].
	^ verdict := #initialised
]

{ #category : #deciding }
BindingReport >> decidePlain: assignments reads: reads in: aSource [
	| statement early |
	assignments isEmpty ifTrue: [
		| hint |
		hint := followsInitialiser
			ifTrue: [ '; an initialiser is a primary, so `| x := self ' , name asString , ' |` declares `x := self` and a temporary `' , name asString , '`: write `| x := (self ' , name asString , ') |`' ]
			ifFalse: [ '' ].
		^ self violate: #unassignedBinding
			problem: '`' , name asString , '` is never assigned, but a plain temporary is an assign-once binding (ADR-012 §2): assign it, initialise it (`| ' , name asString , ' := expr |`) or declare `| var ' , name asString , ' |` for a nil cell' , hint
			start: declarationStart end: declarationEnd in: aSource ].
	assignments doWithIndex: [ :assignment :position |
		(assignment at: 4) ifTrue: [
			^ self violate: #assignmentInsideBlock
				problem: '`' , name asString , '` is assigned inside a block, but a plain temporary is bound by an assignment statement of its own scope (ADR-012 §2): declare `| var ' , name asString , ' |` for a mutable cell'
				start: (assignment at: 2) end: (assignment at: 3) in: aSource ].
		(assignment at: 1) == #assignmentExpression ifTrue: [
			^ self violate: #assignmentInExpression
				problem: '`' , name asString , '` is assigned inside an expression, but a plain temporary is bound by an assignment statement of its own (`' , name asString , ' := expr.`, ADR-012 §2): make the assignment a statement or declare `| var ' , name asString , ' |`'
				start: (assignment at: 2) end: (assignment at: 3) in: aSource ].
		position > 1 ifTrue: [
			^ self violate: #reassignedBinding
				problem: '`' , name asString , '` is assigned more than once, but a plain temporary is an assign-once binding (ADR-012 §2): declare `| var ' , name asString , ' |` for a mutable cell'
				start: (assignment at: 2) end: (assignment at: 3) in: aSource ] ].
	statement := assignments first.
	early := reads detect: [ :each | (each at: 2) < (statement at: 3) ] ifNone: [ nil ].
	early isNil ifFalse: [ ^ self earlyRead: early initialised: false in: aSource ].
	statementStart := statement at: 2.
	statementEnd := statement at: 3.
	^ verdict := #bound
]

{ #category : #deciding }
BindingReport >> earlyRead: anEvent initialised: aBoolean in: aSource [
	"A read before the binding (bindings::early_read): a capture when the read is nested."
	| what fix |
	what := aBoolean ifTrue: [ 'its initialiser has run' ] ifFalse: [ 'its assignment statement' ].
	fix := aBoolean ifTrue: [ 'initialisers run in declaration order' ] ifFalse: [ 'assign it first or declare `| var ' , name asString , ' |`' ].
	^ (anEvent at: 4)
		ifTrue: [
			self violate: #captureBeforeAssignment
				problem: 'a block references `' , name asString , '` before ' , what , ' and would capture nil (ADR-012 §2): ' , fix
				start: (anEvent at: 2) end: (anEvent at: 3) in: aSource ]
		ifFalse: [
			self violate: #useBeforeAssignment
				problem: '`' , name asString , '` is read before ' , what , ', but it is an immutable binding (ADR-012 §2): ' , fix
				start: (anEvent at: 2) end: (anEvent at: 3) in: aSource ]
]

{ #category : #deciding }
BindingReport >> violate: aRule problem: aString start: aStart end: anEnd in: aSource [
	violation := PolicyError rule: aRule problem: aString start: aStart end: anEnd in: aSource.
	^ verdict := #violation
]

{ #category : #printing }
BindingReport >> printOn: aStream [
	aStream nextPutAll: name asString; nextPutAll: ' ('; nextPutAll: form asString; nextPutAll: ': '; nextPutAll: verdict printString; nextPut: $)
]
