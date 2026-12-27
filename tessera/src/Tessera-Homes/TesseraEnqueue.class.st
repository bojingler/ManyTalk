"I carry one outbox instruction from the application's code to the turn that runs it (TESSERA §1.2, §6.4.1): TesseraOutbox enqueue: asks the turn with me (TesseraTurn ask:), and the home, which answers its evaluation's questions inside its transaction, collects the instruction and answers its ordinal. Outside a turn enqueue: refuses. An evaluation that is rolled back takes its instructions with it."
Class {
	#name : #TesseraEnqueue,
	#superclass : #IdentityObject,
	#instVars : [ 'instruction' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraEnqueue class >> instruction: anInstruction [
	^ self new setInstruction: anInstruction
]

{ #category : #accessing }
TesseraEnqueue >> instruction [
	^ instruction
]

{ #category : #initialization }
TesseraEnqueue >> setInstruction: anInstruction [
	instruction := anInstruction
]

{ #category : #asking }
TesseraEnqueue >> outsideTurn [
	"No turn runs here."
	^ nil
]
