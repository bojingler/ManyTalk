"I am signalled, before any effect, by a primitive that received an argument outside its
vocabulary (ADR-011 C.4): an unknown mode symbol in Object >> boundaryAssessmentFor:mode:
(#repeatedSharing or #transfer), or an unknown injection point, allocation class or operation
symbol in RuntimeFaultInjection failAt:class:operation:nth:during:. An Error with a typed
escape schema."
Class {
	#name : #InvalidArgument,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidArgument, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Exceptions'
}
