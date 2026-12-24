"I describe one entry of an AnswerPlan (spec §19.12.6): which exceptions it selects, the restart it
chooses for them, the arguments, and how often it applies at most in one evaluation of the governed
block. selectorKind says what selector is:

- #kindOf: an exception class, or an Array of them for a set; their subclasses are selected too;
- #exactly: an exception class, without its subclasses;
- #tag: the ExceptionEscapeSchema that is the tag; its exceptionClass alone is selected;
- #every: nil; whatever is signalled is selected.

I am a value and only describe: a plan is made by the class methods of AnswerPlan, not of me."
Class {
	#name : #AnswerPlanEntry,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #selectorKind, #selector, #restartName, #arguments, #bound ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
AnswerPlanEntry class >> fromRow: aRow [
	"aRow is one of the runtime's: { kind. selector. restart. arguments. bound }, a set of classes always
	an Array."
	| kind selector |
	kind := aRow at: 1.
	selector := aRow at: 2.
	^ self basicNew
		setKind: kind
			selector: ((kind == #kindOf and: [ selector size = 1 ]) ifTrue: [ selector at: 1 ] ifFalse: [ selector ])
			restartName: (aRow at: 3)
			arguments: (aRow at: 4)
			bound: (aRow at: 5);
		complete
]

{ #category : #initialization }
AnswerPlanEntry >> setKind: aSymbol selector: aSelector restartName: aName arguments: anArray bound: anInteger [
	selectorKind := aSymbol.
	selector := aSelector.
	restartName := aName.
	arguments := anArray.
	bound := anInteger
]

{ #category : #accessing }
AnswerPlanEntry >> selectorKind [
	"#kindOf, #exactly, #tag or #every."
	^ selectorKind
]

{ #category : #accessing }
AnswerPlanEntry >> selector [
	"What selects: a class, an Array of classes, a tag or nil, as selectorKind says."
	^ selector
]

{ #category : #accessing }
AnswerPlanEntry >> restartName [
	^ restartName
]

{ #category : #accessing }
AnswerPlanEntry >> arguments [
	"What the restart is evaluated with, a read-only Array."
	^ arguments
]

{ #category : #accessing }
AnswerPlanEntry >> bound [
	"How often I apply at most in one evaluation of the governed block."
	^ bound
]

{ #category : #printing }
AnswerPlanEntry >> printOn: aStream [
	self isReadOnly ifFalse: [ ^ super printOn: aStream ].
	aStream print: (selectorKind == #tag ifTrue: [ selector tagName ] ifFalse: [ selector ]).
	selectorKind == #kindOf ifFalse: [ aStream space; nextPutAll: selectorKind ].
	aStream nextPutAll: ' -> '; print: restartName.
	bound = 1 ifFalse: [ aStream nextPutAll: ' times: '; print: bound ]
]
