"I am signalled where an operation would make or change a protected runtime object without the protocol of its class (spec §28.2): shallowCopy, copy and
deepCopy of one, basicNew and basicNew: of its class or of a class below it, and instVarAt:put:, instVarNamed:put: and basicAt:put: into one. Nothing has
happened then, and the object is as it was.

Protected are the objects whose state or authority the runtime establishes: processes, futures, tasks, scopes, actors' references and controls, regions and
their controls, leases, receivers and arguments of a transfer, shared storage and the references to it, live offers, blocks, safe callables, contexts,
classes and methods, and Processor. To hand one on, hand on the object itself. To have another one, ask its class for it: OwnedRegion create, [ ] future.

deepCopy of something that holds such an object keeps it, as it keeps a value. basicIsProtected tells whether an object is one. basicNew is refused with me
for SmallInteger, Float, Character and the classes of nil, true and false too, whose objects the runtime alone makes."
Class {
	#name : #ProtectedObjectError,
	#superclass : #Error,
	#escapeSchema : { #tag : #ProtectedObjectError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
