"I hold answers that are decided before anything has failed (spec §19.12.6; ADR-041 F): for the
exceptions that an entry selects, the restart to choose and its arguments.

	AnswerPlan on: ParseError choose: #useValue with: { Entry malformed }

An operation that is given me asks me when an exception has found no handler in the block that I
govern. The first of my entries that selects the exception, names a restart on offer
(withRestart:offering:do:), brings the arguments its declaration asks for and is not used up is applied:
the restart runs at the signal point, and the block goes on. An offer's description lists 32 restarts at
most; I find every one on offer. Otherwise the exception leaves the block as it does without me. Entries
are tried in their order, plan , otherPlan puts them one after another, and none goes before another for
being more specific.

An entry selects as a handler does, or less. on: takes an exception class, which selects its subclasses
too, those defined later included, or a set (ParseError, ZeroDivide). onExactly: selects one class
without its subclasses. onTagOf: records the tag of the escape schema of a class, which that class alone
has. onEveryExceptionChoose: selects all. Matching compares classes and sends nothing: a class that
overrides handles: is selected by its place in the hierarchy alone.

An entry applies once in each evaluation of the governed block, or as often as times: says, however many
classes it selects.

I am read-only, and only the runtime makes me, which reads everything when I am constructed: a set or an
Array that changes later does not change me. What is no selector, name or number of times is
InvalidArgument then. My arguments are looked at when I go somewhere: a child takes me only when each of
them may enter it (§7), and the operation is refused before anything of it is accepted. Whoever holds me
holds my arguments. I give nobody any authority, and children of a governed block are not governed by me.

Futures, tasks, forks, parallel operations and transactions take me, and the body of a TaskScope
(run:answering:)."
Class {
	#name : #AnswerPlan,
	#superclass : #IdentityObject,
	#instVars : [ 'rows' ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
AnswerPlan class >> new [
	"A plan is made of its entries."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
AnswerPlan class >> on: anExceptionSelector choose: aName with: anArray [
	"Answer the exceptions of anExceptionSelector, a class with its subclasses or an ExceptionSet, by
	the restart aName with the arguments in anArray, once."
	^ self on: anExceptionSelector choose: aName with: anArray times: 1
]

{ #category : #'instance creation' }
AnswerPlan class >> on: anExceptionSelector choose: aName with: anArray times: anInteger [
	"As on:choose:with:, up to anInteger times in one evaluation of the governed block."
	| classes |
	classes := (anExceptionSelector isMemberOf: ExceptionSet)
		ifTrue: [ anExceptionSelector exceptionClasses ]
		ifFalse: [ { anExceptionSelector } ].
	^ self primSelecting: #kindOf of: classes choose: aName with: anArray times: anInteger
]

{ #category : #'instance creation' }
AnswerPlan class >> onExactly: anExceptionClass choose: aName with: anArray [
	"As on:choose:with:, without the subclasses of anExceptionClass."
	^ self onExactly: anExceptionClass choose: aName with: anArray times: 1
]

{ #category : #'instance creation' }
AnswerPlan class >> onExactly: anExceptionClass choose: aName with: anArray times: anInteger [
	^ self primSelecting: #exactly of: anExceptionClass choose: aName with: anArray times: anInteger
]

{ #category : #'instance creation' }
AnswerPlan class >> onTagOf: anExceptionClass choose: aName with: anArray [
	"As onExactly:choose:with:, recording the tag of the escape schema that anExceptionClass has
	established (§19.11.2). InvalidArgument for a class without one."
	^ self onTagOf: anExceptionClass choose: aName with: anArray times: 1
]

{ #category : #'instance creation' }
AnswerPlan class >> onTagOf: anExceptionClass choose: aName with: anArray times: anInteger [
	^ self primSelecting: #tag of: anExceptionClass choose: aName with: anArray times: anInteger
]

{ #category : #'instance creation' }
AnswerPlan class >> onEveryExceptionChoose: aName with: anArray [
	"Answer whatever is signalled by the restart aName, where it is on offer."
	^ self onEveryExceptionChoose: aName with: anArray times: 1
]

{ #category : #'instance creation' }
AnswerPlan class >> onEveryExceptionChoose: aName with: anArray times: anInteger [
	^ self primSelecting: #every of: nil choose: aName with: anArray times: anInteger
]

{ #category : #private }
AnswerPlan class >> checked: anObject [
	"anObject, for an operation that is governed by it; InvalidArgument when it is no plan that the
	runtime made. A program can make an object of my class, but no read-only one."
	((anObject isMemberOf: AnswerPlan) and: [ anObject isReadOnly ]) ifTrue: [ ^ anObject ].
	^ InvalidArgument signal: 'a plan made by AnswerPlan on:choose:with: or a sibling of it is expected, not ', anObject printString
]

{ #category : #private }
AnswerPlan class >> primSelecting: aKind of: aSelector choose: aName with: anArray times: anInteger [
	"The runtime checks and copies what an entry is made of; InvalidArgument for what is none."
	<primitive: #answerPlanMake>
	^ self primitiveFailed
]

{ #category : #composing }
AnswerPlan >> , aPlanOrElement [
	"With another AnswerPlan, one plan with my entries before those of aPlanOrElement, each with its bound.
	With a request or anything else that a CapturePlan takes, the CapturePlan of both (ADR-041 G)."
	^ (aPlanOrElement isMemberOf: AnswerPlan)
		ifTrue: [ self primFollowedBy: aPlanOrElement ]
		ifFalse: [ self asCapturePlan , aPlanOrElement ]
]

{ #category : #private }
AnswerPlan >> primFollowedBy: anAnswerPlan [
	"InvalidArgument when one of us is none that the runtime made."
	<primitive: #answerPlanMake>
	^ self primitiveFailed
]

{ #category : #converting }
AnswerPlan >> asCapturePlan [
	"The plan that governs a child by me and requests nothing else (ADR-041 G)."
	^ CapturePlan answering: self
]

{ #category : #accessing }
AnswerPlan >> entries [
	"An AnswerPlanEntry for each of my entries, in the order in which they are tried. InvalidArgument
	for an object of my class that a program made, which is no plan."
	AnswerPlan checked: self.
	^ (rows collect: [ :each | AnswerPlanEntry fromRow: each ]) asArray
]

{ #category : #private }
AnswerPlan >> privateCounts [
	"How often each entry has been applied in an evaluation that begins, in the process's own region
	whatever allocation domain is selected."
	AllocationDomain current isNil ifFalse: [ ^ AllocationDomain select: nil during: [ self privateCounts ] ].
	^ Array new: rows size withAll: 0
]

{ #category : #printing }
AnswerPlan >> printOn: aStream [
	"An object of my class that a program made is no plan: it prints as any object, and nothing it holds
	is looked at."
	self isReadOnly ifFalse: [ ^ super printOn: aStream ].
	aStream nextPutAll: 'an AnswerPlan('.
	self entries do: [ :each | aStream print: each ] separatedBy: [ aStream nextPutAll: ', ' ].
	aStream nextPut: $)
]
