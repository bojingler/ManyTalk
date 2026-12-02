"I am signalled when a request ID's session was compacted at the home (TESSERA §1.4 rule 1, SessionRetired(sessionId, disposition); §1.5): its per-key records are gone, and my message carries the session's disposition there — NoAdmissions, the proof that no key of the session ran at the home, so neither did this one; HadAdmissions, some key of it ran there, this one perhaps; or none, once the home has dropped the record, when the answer proves nothing about the key and whether to issue the work again is the application's decision."
Class {
	#name : #TesseraSessionRetired,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraSessionRetired, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}
