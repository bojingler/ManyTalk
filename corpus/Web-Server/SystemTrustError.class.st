"Signalled by SystemTrust (ADR-T01 F row H8; slice tessera-hood-trust, on the branch TESSERA) when an operation on a key or a secret is refused or fails: an argument refused before the host is asked, no directory of keys or of secrets granted, a name that is taken or names nothing, a key file that is damaged or of another kind, an I/O failure. Its text names the operation and the key's name, never a key, a secret or a path; the host's own reason does not reach the image (PRIMITIVES.md, Failure). A signature or a code that does not hold is no error: the check answers false. I have a typed escape schema, so that a check refused inside a transaction crosses its boundary as myself."
Class {
	#name : #SystemTrustError,
	#superclass : #Error,
	#escapeSchema : { #tag : #SystemTrustError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Web-Server'
}
