"I am signalled when a String handed to Compiler evaluate: cannot be compiled: a syntax error,
an undeclared variable or a ManyTalk policy violation (ADR-004: a statement after ^, a store
into an argument). My messageText names the line, column and problem."
Class {
	#name : #CompilationError,
	#superclass : #Error,
	#escapeSchema : { #tag : #CompilationError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'System'
}
