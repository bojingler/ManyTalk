"I am signalled when a request ID's session is closed at the home and the request never ran there (TESSERA §1.4 rule 4, ClosedSession(sessionId); §1.5 'Session lifetime'): the closure forbids every new admission under the session, so the key will never run at that home, and the work may be issued again under a new session. My message names the session."
Class {
	#name : #TesseraSessionClosed,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraSessionClosed, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}
