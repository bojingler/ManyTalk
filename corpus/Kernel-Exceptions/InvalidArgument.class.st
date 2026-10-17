"I am signalled, before any effect, by a primitive or a kernel method that received an argument
outside its vocabulary (ADR-011 C.4): an unknown mode symbol in Object >>
boundaryAssessmentFor:mode: (#repeatedSharing or #transfer), an unknown injection point,
allocation class or operation symbol in RuntimeFaultInjection failAt:class:operation:nth:during:,
the under: argument of a boundary-crossing operation that is not a capture plan (asCapturePlan:
anything but a CapturePlan or an Array of Symbols, ADR-013), or a generator capacity that is not
a positive Integer. An Error with a typed escape schema."
Class {
	#name : #InvalidArgument,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidArgument, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Exceptions'
}
