"I override == and ~~ (ObjectProtocolTest >> testAnOverrideOfIdentityIsWhatBothExecutorsSend; the
review of slice WS-K90): an inlined ifNil: is a send of == for a heap receiver, so it reaches me
under the reference executor and in compiled code alike. Whether defining == or ~~ becomes a policy
error is the administrator's open item; until then the executors agree on what I answer."
Class {
	#name : #IdentityOverrideFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #comparing }
IdentityOverrideFixture >> == anObject [
	^ true
]

{ #category : #comparing }
IdentityOverrideFixture >> ~~ anObject [
	^ false
]

{ #category : #probing }
IdentityOverrideFixture class >> report [
	"What the nil tests answer for an instance: the sends of == and ~~ reach the overrides, nil's own
	== does not, an inlined ifNil: follows the override (its nil arm runs; an ifNotNil: alone answers
	the receiver), and equal words are identical before any send."
	| odd |
	odd := self new.
	^ { odd == nil. odd ~~ nil. nil == odd. odd == 3. odd ifNil: [ #nilArm ] ifNotNil: [ :o | #notNilArm ]. ((odd ifNotNil: [ :o | 7 ]) isKindOf: IdentityOverrideFixture). odd == odd. odd == self new }
]
