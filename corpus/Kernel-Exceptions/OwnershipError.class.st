"Minimum-protocol error category (spec §4.11.4): missing or revoked authority. Signalled before any protected state is inspected or changed (§8.11.8), for example by access to another owner's region, by a region operation of a non-owner, or by lifecycle inspection through a non-authorizing Process reference."
Class {
	#name : #OwnershipError,
	#superclass : #Error,
	#escapeSchema : { #tag : #OwnershipError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
