"Fixture of examples 7 and 16 (§33.6 items 7 and 16): an identity object, the account record of
§28.6.5, whose balance field holds a money value. Installing a replacement value is an ordinary
store into this owned record (§28.6.4): the account keeps its identity and identity hash, only
the contents of one field change. Example 16 moves money between two accounts with transfer:from:to:,
one transaction that deposits and then withdraws; withdraw: signals ExampleInsufficientFunds when
the balance is too small, carrying the account itself, the amount requested and the balance
available, after the deposit already happened — which the transaction's abort undoes."
Class {
	#name : #ExampleAccount,
	#superclass : #IdentityObject,
	#instVars : [ 'holder', 'balance' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleAccount class >> holder: aString balance: aMoney [
	^ self new setHolder: aString balance: aMoney
]

{ #category : #transfers }
ExampleAccount class >> transfer: aMoney from: aSource to: aDestination [
	"Move aMoney from aSource to aDestination as one transaction (§16.1) and answer aMoney: the
	deposit comes first, so a withdrawal that fails leaves a half-done transfer behind, which the
	abort removes (§16.2); the caller's handlers receive the failure after the rollback (§18.2)."
	^ Transaction atomic: [
		aDestination deposit: aMoney.
		aSource withdraw: aMoney.
		aMoney ]
]

{ #category : #initialization }
ExampleAccount >> setHolder: aString balance: aMoney [
	holder := aString.
	balance := aMoney
]

{ #category : #accessing }
ExampleAccount >> holder [
	^ holder
]

{ #category : #accessing }
ExampleAccount >> balance [
	^ balance
]

{ #category : #accessing }
ExampleAccount >> balance: aMoney [
	"Install a replacement value: an ordinary store into an owned identity object (§28.6.4)."
	balance := aMoney
]

{ #category : #transfers }
ExampleAccount >> deposit: aMoney [
	"Add aMoney to the balance: a new value stored into this record."
	balance := balance + aMoney
]

{ #category : #transfers }
ExampleAccount >> withdraw: aMoney [
	"Take aMoney from the balance, or signal ExampleInsufficientFunds — with this account, aMoney
	and the balance — when the balance is the smaller amount."
	balance < aMoney ifTrue: [
		^ (ExampleInsufficientFunds account: self requested: aMoney available: balance)
			signal: 'insufficient funds' ].
	balance := balance - aMoney
]
