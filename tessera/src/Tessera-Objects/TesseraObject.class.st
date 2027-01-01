"I am the root of the application's persistent remote objects (TESSERA §1.1; ADR-T01 B), a subclass of the kernel's third root RemoteObject (§1, the decision T10): an instance of a subclass of mine is resident in exactly one home, for ever, an ordinary identity object there whose fields may hold any object the codec can encode — values, collections, other residents, references to objects of other homes — and the one kind of object that may leave its home, as a stand-in of its class (RemoteStandIn, H0.6). Under RemoteObject my subclasses inherit Object's protocol alone, none of IdentityObject's (objectId: a remote object's identity is its OID). Applications subclass me with named instance variables only, for now: an indexable remote class waits for a data type of its own (T6)."
Class {
	#name : #TesseraObject,
	#superclass : #RemoteObject,
	#category : 'Tessera-Objects'
}

{ #category : #'class definition' }
TesseraObject class >> layoutAdvice [
	"Why a subclass of mine keeps its variables, and what to do instead: the end of a sentence that begins with 'the objects of Crate'. The kernel's tools read it from the pragma where a change of such a class is asked for, and run nothing."
	<layoutAdvice: 'may be stored by a TESSERA home, which keeps their values in the order of the variables and without names: add a class of another name and move the contents over with a request (tessera/docs/deploying.md)'>
	^ self
]
