"I am signalled by a home's turn to leave the transaction of an evaluation that is refused, NotAdmitted (TESSERA §1.4): my messageText is the reason, and my counters carry out of the attempt, as the canonical bytes of [nextSerial, nextEffect], how far the leader's allocation had gone, so that the IDs the evaluation took stay burned (§1.1.1: 'Its IDs are burned'), as a committed entry's counters carry them (TesseraHomeEntries). The leader alone knows them; a replica never does, and needs not: a later term allocates from a block of its own."
Class {
	#name : #TesseraTurnRefused,
	#superclass : #Error,
	#instVars : [ 'counters' ],
	#escapeSchema : { #tag : #TesseraTurnRefused, #delivery : #typed, #fields : { #messageText : #immutableText, #counters : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraTurnRefused class >> reason: aReason serials: aSerial effects: anEffect [
	^ self new setCounters: (TesseraTce encode: { aSerial. anEffect }); messageText: aReason; yourself
]

{ #category : #accessing }
TesseraTurnRefused >> nextEffect [
	^ (TesseraTce decode: counters) last
]

{ #category : #accessing }
TesseraTurnRefused >> nextSerial [
	^ (TesseraTce decode: counters) first
]

{ #category : #initialization }
TesseraTurnRefused >> setCounters: someBytes [
	counters := someBytes
]
