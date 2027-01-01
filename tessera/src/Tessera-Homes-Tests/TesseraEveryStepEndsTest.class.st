"The search of TesseraEveryStepTest where the home's turn ends by itself at the contact, as the kernel ends one that runs out of memory: what it left undone the next one finds."
Class {
	#name : #TesseraEveryStepEndsTest,
	#superclass : #TesseraEveryStepTest,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraEveryStepEndsTest class >> testSelectors [
	"The cases of TesseraEveryStepTest, and mine."
	^ TesseraEveryStepTest testSelectors , super testSelectors
]

{ #category : #running }
TesseraEveryStepEndsTest >> kinds [
	^ #(#end)
]
