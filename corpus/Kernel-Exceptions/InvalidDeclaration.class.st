"I am signalled when the runtime rejects a declaration: a value descriptor (spec §1.7.1, §1.9.2: duplicate fields, key entries that are not fields, unsupported constraints), a descriptor change that would affect existing values (§1.10, §28.6), or an escape schema (§19.11.3). Rejection establishes nothing."
Class {
	#name : #InvalidDeclaration,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidDeclaration, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
