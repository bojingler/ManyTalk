"I am an object of an application that sells from a stock, a stand-in (TesseraStock): sell:for:, sellAll:for: and sell:orLookAt:for: are the examples of tessera/docs/answers.md, 'Through Tessera', as they stand there and in the skill requests. Change them there and here."
Class {
	#name : #TesseraSellerFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'stock' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #'instance creation' }
TesseraSellerFixture class >> of: aStandIn [
	^ self new setStock: aStandIn; yourself
]

{ #category : #selling }
TesseraSellerFixture >> sell: anOrderId for: aSession [
    | var left |
    left := 5.
    ^ [ Tessera
            atomicOn: stock
            requestId: (aSession requestId: anOrderId)
            send: #sellOneFor:
            withArguments: { anOrderId } ]
        on: TesseraUnavailable
        do: [ :e |
            left := left - 1.
            (left > 0 and: [ e canSendAgain ]) ifTrue: [ e invokeRestart: #sendAgain ].
            e pass ]
]

{ #category : #selling }
TesseraSellerFixture >> sellAll: someOrderIds for: aSession [
    | shop requestIds |
    shop := stock.
    requestIds := someOrderIds collect: [ :each | aSession requestId: each ].
    ^ requestIds
        parallelCollect: [ :id |
            Tessera atomicOn: shop requestId: id send: #sellOneFor: withArguments: { id token utf8Decoded } ]
        answering: (AnswerPlan on: TesseraUnavailable choose: #sendAgain with: #() times: 9)
]

{ #category : #selling }
TesseraSellerFixture >> sell: anOrderId orLookAt: anotherStock for: aSession [
    | sold |
    sold := [ self sell: anOrderId for: aSession ] on: TesseraUnavailable do: [ :e | e return: nil ].
    ^ sold ifNil: [ anotherStock count ]
]

{ #category : #initialization }
TesseraSellerFixture >> setStock: aStandIn [
	stock := aStandIn
]
