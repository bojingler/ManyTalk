"I am signalled when this machine cannot do its own part of the trust suite (TM7's slice 7e): a key or a secret that it names is not there or not granted to the process, its file is damaged, or the host has no suite (SystemTrustError). I say nothing of a peer: what it presented was neither accepted nor refused, so whoever was judging it records no refusal on my account. My message is the runtime's own, which names the key and never what it holds."
Class {
	#name : #TesseraTrustUnavailable,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraTrustUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Trust'
}
