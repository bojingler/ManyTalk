"I carry one outbox instruction from the application's code to the turn that runs it (TESSERA §1.2, §6.4.1): TesseraOutbox enqueue: signals me, and the home's evaluation, which handles me around the operation inside its transaction, collects the instruction and resumes me with its ordinal. A notification is dynamically scoped, so I need no class-side state: outside a turn nobody handles me and enqueue: refuses. An evaluation that is rolled back takes its instructions with it."
Class {
	#name : #TesseraEnqueue,
	#superclass : #Notification,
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
