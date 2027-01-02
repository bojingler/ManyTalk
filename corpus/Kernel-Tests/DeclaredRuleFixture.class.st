"Fixture of ClassSideStateTest and ClassDefinitionTest (§4.9.3, §4.9.4, §6.4): the rules of the declarations themselves name class variables with a form, their own
among them."
Class {
	#name : #DeclaredRuleFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'once Limit := [ Limit := 10. 20 ]', 'once Itself := [ Itself ]', 'once First := [ Second + 1 ]', 'once Second := [ 5 ]', 'dynamic Current := 3', 'once OfCurrent := [ Current ]', 'local Share := [ Current + 1 ]', 'local Own := [ Own := 4. 5 ]', 'local OwnItself := [ OwnItself ]', 'once Extent := [ Current value: 8 during: [ Current ] ]' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
DeclaredRuleFixture class >> limit [
	^ Limit
]

{ #category : #accessing }
DeclaredRuleFixture class >> itself [
	^ Itself
]

{ #category : #accessing }
DeclaredRuleFixture class >> first [
	^ First
]

{ #category : #accessing }
DeclaredRuleFixture class >> ofCurrent [
	^ OfCurrent
]

{ #category : #accessing }
DeclaredRuleFixture class >> share [
	^ Share
]

{ #category : #accessing }
DeclaredRuleFixture class >> own [
	^ Own
]

{ #category : #accessing }
DeclaredRuleFixture class >> ownItself [
	^ OwnItself
]

{ #category : #accessing }
DeclaredRuleFixture class >> extent [
	^ Extent
]
