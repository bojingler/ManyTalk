"The search of TesseraEveryStepOfARestorationTest where the log has no room for what is proposed at the contact. Apart from it, since each case has its own bound of steps."
Class {
	#name : #TesseraEveryStepOfARestorationWithoutRoomTest,
	#superclass : #TesseraEveryStepOfARestorationTest,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraEveryStepOfARestorationWithoutRoomTest class >> testSelectors [
	"The cases of TesseraEveryStepOfARestorationTest, and mine."
	^ TesseraEveryStepOfARestorationTest testSelectors , super testSelectors
]

{ #category : #running }
TesseraEveryStepOfARestorationWithoutRoomTest >> kinds [
	^ #(#full)
]
