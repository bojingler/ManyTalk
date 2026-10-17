"I am signalled by Task >> priority: for a base band outside the task's priority range (spec
§8.11.6; ADR-011 C.4): the ledger record and the scheduler slot are left unchanged. Bands are
0 (low), 1 (normal, the default) and 2 (high); base priority affects latency and never starves
(§27.2). An Error with a typed escape schema."
Class {
	#name : #InvalidPriority,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidPriority, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Exceptions'
}
