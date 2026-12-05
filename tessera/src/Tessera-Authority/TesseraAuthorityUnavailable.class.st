"I am signalled when the identity authority is down (TesseraAuthority crash, a simulated world's fault { #authority. #stop }; TM4's slice 4f3): every act is refused until it restarts, and nothing is recorded. Unlike the refusals of my superclass, I say nothing of the request: asked again after the restart, it may be granted (§7.2 L2371: while the authority is away, new sessions and ranges are refused; §7.6 L2686, L2690)."
Class {
	#name : #TesseraAuthorityUnavailable,
	#superclass : #TesseraAuthorityRefused,
	#escapeSchema : { #tag : #TesseraAuthorityUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Authority'
}
