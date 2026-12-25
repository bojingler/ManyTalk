"Stack (Pharo's, slice WS-L1c): push:, pop and top at the top, empty pops and tops refused, do:
from the top down, add: at the bottom so that withAll: and collect: keep do:'s order, and an
owned Stack's pushes and pops inside an aborted attempt rolled back (§17.4)."
Class {
	#name : #StackTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
StackTest >> testPushPopTop [
	| stack |
	stack := Stack new.
	self assert: stack isEmpty.
	self assert: 1 equals: (stack push: 1).
	stack push: 2; push: 3.
	self assert: 3 equals: stack size.
	self assert: 3 equals: stack top.
	self assert: 3 equals: stack pop.
	self assert: 2 equals: stack pop.
	self assert: 1 equals: stack top.
	self deny: stack isEmpty
]

{ #category : #tests }
StackTest >> testAnEmptyStackRefusesPopAndTop [
	self should: [ Stack new pop ] raise: Error.
	self should: [ Stack new top ] raise: Error
]

{ #category : #tests }
StackTest >> testDoGoesFromTheTopDown [
	| stack |
	stack := Stack new.
	stack push: 1; push: 2; push: 3.
	self assert: #(3 2 1) asArray equals: stack asArray
]

{ #category : #tests }
StackTest >> testWithAllAndCollectKeepTheOrder [
	| stack collected |
	stack := Stack withAll: #(1 2 3).
	self assert: 1 equals: stack top.
	collected := stack collect: [ :each | each * 10 ].
	self assert: Stack equals: collected class.
	self assert: #(10 20 30) asArray equals: collected asArray.
	self assert: 10 equals: collected pop
]

{ #category : #tests }
StackTest >> testRemoveAndCopy [
	| stack copy |
	stack := Stack new.
	stack push: 1; push: 2; push: 1.
	stack remove: 1.
	self assert: #(2 1) asArray equals: stack asArray.
	copy := stack copy.
	copy push: 9.
	self assert: 2 equals: stack size.
	self assert: 9 equals: copy top
]

{ #category : #tests }
StackTest >> testAnAbortedAttemptRollsBackThePushesAndPops [
	| stack |
	stack := Stack new.
	stack push: 1; push: 2.
	[ Transaction atomic: [
		stack pop.
		stack push: 7; push: 8.
		1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: #(2 1) asArray equals: stack asArray
]
