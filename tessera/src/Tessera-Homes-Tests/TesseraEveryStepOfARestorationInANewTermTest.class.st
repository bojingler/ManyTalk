"The search of TesseraEveryStepOfARestorationTest where two things come together: another leader has done its work, and the turn ends after that. Apart from it, since each case has its own bound of steps."
Class {
	#name : #TesseraEveryStepOfARestorationInANewTermTest,
	#superclass : #TesseraEveryStepOfARestorationTest,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraEveryStepOfARestorationInANewTermTest class >> testSelectors [
	"The cases of TesseraEveryStepOfARestorationTest, and mine."
	^ TesseraEveryStepOfARestorationTest testSelectors , super testSelectors
]

{ #category : #running }
TesseraEveryStepOfARestorationInANewTermTest >> kinds [
	^ #(#leadThenEnd)
]
