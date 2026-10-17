"I am signalled, before any effect, when ordinary code modification or reflection attempts to replace, shadow or redirect a protected semantic operation (spec §1.7.4, §28.3): installing =, ==, hash or identityHash on a value class, reassigning the class of a value, or any other attempt to make a method dictionary control semantic equality, hashing, completion or descriptor interpretation."
Class {
	#name : #ProtectedSemanticsError,
	#superclass : #Error,
	#escapeSchema : { #tag : #ProtectedSemanticsError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
