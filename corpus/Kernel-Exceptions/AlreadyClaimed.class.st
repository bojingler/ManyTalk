"Minimum-protocol error category (spec §4.11.4): a second claim of a transfer result (§4.19)."
Class {
	#name : #AlreadyClaimed,
	#superclass : #Error,
	#escapeSchema : { #tag : #AlreadyClaimed, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
