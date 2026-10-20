"Minimum-protocol error category (spec §4.11.4): missing or revoked authority. Signalled before any protected state is inspected or changed (§8.11.8), for example by access to another owner's region, by a region operation of a non-owner, or by lifecycle inspection through a non-authorizing Process reference. My subclass AccessSuspended refines me for authority that is present but suspended by a live ordinary grant (§4.15.6; ADR-019 I.1): an on: OwnershipError do: handler receives both, and e class tells them apart."
Class {
	#name : #OwnershipError,
	#superclass : #Error,
	#escapeSchema : { #tag : #OwnershipError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
