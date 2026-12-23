"I am signalled when the identity authority refuses to issue a session because as many are open at the authority as the profile allows: LimitExceeded(openSessions) (TESSERA §1.5 L813, L2541; Appendix A L3326, 100,000; TM6's slice 6b). Nothing is issued or recorded for a request that raised me, and the refusal conforms only while that many are open, each of which closes within T_session. A caller that is refused asks again once a session has closed."
Class {
	#name : #TesseraOpenSessionsExceeded,
	#superclass : #TesseraAuthorityRefused,
	#escapeSchema : { #tag : #TesseraOpenSessionsExceeded, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Authority'
}
