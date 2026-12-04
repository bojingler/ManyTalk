"I am signalled when a deployment's static directory (TesseraDirectory) refuses to record a home: one it records already, its placement fixed (Appendix A: static directory, fixed placement), or one past the profile's bound on homes (TesseraProfile homesBound). Nothing is recorded for a request that raised me."
Class {
	#name : #TesseraDirectoryRefused,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraDirectoryRefused, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Authority'
}
