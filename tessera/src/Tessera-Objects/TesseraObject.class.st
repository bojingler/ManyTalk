"I am the root of the application's persistent remote objects (TESSERA §1.1; ADR-T01 B): an instance of a subclass of mine is resident in exactly one home, for ever, an ordinary object there whose fields may hold any object the codec can encode — values, collections, other residents, references to objects of other homes — and the one kind of object that may leave its home, as a reference. I sit under IdentityObject until the kernel's third root RemoteObject exists (hood item H1, decision T10), and then under it, which changes nothing of my subclasses' code. Applications subclass me with named instance variables only, for now: an indexable remote class waits for a data type of its own (T6)."
Class {
	#name : #TesseraObject,
	#superclass : #IdentityObject,
	#category : 'Tessera-Objects'
}
