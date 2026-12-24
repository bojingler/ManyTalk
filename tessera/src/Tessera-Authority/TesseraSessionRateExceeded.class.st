"I am signalled when the identity authority refuses to issue a session because the caller had as many within the last minute as the deployment's session rate allows: LimitExceeded(sessionRate) (TESSERA §1.5 L821, §7.3 L2552; TesseraAuthority sessionRate:; TM7's slice 7o). Nothing is issued or recorded for a request that raised me, and other callers' requests are granted meanwhile. The caller asks again later; one session serves many requests, so that a caller seldom needs a second."
Class {
	#name : #TesseraSessionRateExceeded,
	#superclass : #TesseraAuthorityRefused,
	#escapeSchema : { #tag : #TesseraSessionRateExceeded, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Authority'
}
