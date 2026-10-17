"Fixture of example 7 (§33.6 item 7): the first version of a money value with an amount and a
currency, both in the equality key. Values of this class are completed and immutable: the
version-2 workflow in Example07ValueVersions declares a new concrete class with an additional
scale field at run time and constructs replacements; it never changes an existing ExampleMoney,
its descriptor or its hash (§28.6.2, §28.6.3)."
Class {
	#name : #ExampleMoney,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #amount, #currency ],
	#constraints : { #amount : #number, #currency : #text },
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleMoney class >> amount: aNumber currency: aString [
	^ self basicNew setAmount: aNumber currency: aString; complete
]

{ #category : #initialization }
ExampleMoney >> setAmount: aNumber currency: aString [
	amount := aNumber.
	currency := aString
]

{ #category : #accessing }
ExampleMoney >> amount [
	^ amount
]

{ #category : #accessing }
ExampleMoney >> currency [
	^ currency
]

{ #category : #arithmetic }
ExampleMoney >> + aMoney [
	"Pure: a new value; the receiver and the argument are unchanged."
	currency = aMoney currency ifFalse: [ ^ self error: 'currencies differ' ].
	^ self class amount: amount + aMoney amount currency: currency
]

{ #category : #printing }
ExampleMoney >> printOn: aStream [
	aStream print: amount; space; nextPutAll: currency
]
