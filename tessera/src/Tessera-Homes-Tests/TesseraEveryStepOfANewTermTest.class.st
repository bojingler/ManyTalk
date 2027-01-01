"The search of TesseraEveryStepTest where two things come together: another leader has done its work and the lead is back, so that the home is made ready anew, and the turn ends at the contact, which may be in the middle of that."
Class {
	#name : #TesseraEveryStepOfANewTermTest,
	#superclass : #TesseraEveryStepTest,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraEveryStepOfANewTermTest class >> testSelectors [
	"The cases of TesseraEveryStepTest, and mine."
	^ TesseraEveryStepTest testSelectors , super testSelectors
]

{ #category : #running }
TesseraEveryStepOfANewTermTest >> kinds [
	^ #(#leadThenEnd)
]
