"I am signalled inside a home's turn when the attempt must be refused without anything recorded (TESSERA §1.4, ""What is recorded as Rejected"": a condition that can change without any change to application state — an exceeded profile bound among them, §1.3): my messageText is the reason, as LimitExceeded(transitionBytes), and the turn answers NotAdmitted with it. The application's handlers inside the evaluation pass me on."
Class {
	#name : #TesseraNotAdmitted,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraNotAdmitted, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}
