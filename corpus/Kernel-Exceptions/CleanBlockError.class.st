"I am signalled when a block cannot be taken apart into its code and its captured values, or
put together again from them (branch TESSERA, ADR-T01 F row H10; the TESSERA session's decision
T18): BlockClosure >> cleanParts of a closure that is not clean, CompiledMethod >>
cleanBlockAt:copying: for an index that names no clean block or values that are not the block's.
My reason names why, as a Symbol: #receiver (the block or a block nested in it refers to self,
super or an instance variable), #classVariable (to a class-side variable), #thisContext,
#mutableCell (it captures a var cell of a scope outside the block, which cannot be shipped),
#nonLocalReturn (it contains a ^), #notARuntimeBlock (a closure over a block or a context the
runtime did not make), #noSuchBlock, #notAnArray, #valueCount. An Error with a typed escape
schema, like my neighbours', so that I cross a transaction's boundary as myself."
Class {
	#name : #CleanBlockError,
	#superclass : #Error,
	#instVars : [ 'reason' ],
	#escapeSchema : { #tag : #CleanBlockError, #delivery : #typed, #fields : { #messageText : #immutableText, #reason : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #signalling }
CleanBlockError class >> signalReason: aSymbol [
	"Signal the refusal aSymbol with the text that explains it."
	^ self signalReason: aSymbol text: (self textFor: aSymbol)
]

{ #category : #signalling }
CleanBlockError class >> signalReason: aSymbol text: aString [
	^ self new
		setReason: aSymbol;
		signal: aString
]

{ #category : #private }
CleanBlockError class >> textFor: aSymbol [
	"The explanation of a block's refusal, as BlockClosure >> cleanRefusal names it."
	aSymbol == #receiver
		ifTrue: [ ^ 'the block is not clean: it refers to self, super or an instance variable' ].
	aSymbol == #classVariable
		ifTrue: [ ^ 'the block is not clean: it refers to a class-side variable' ].
	aSymbol == #thisContext ifTrue: [ ^ 'the block is not clean: it refers to thisContext' ].
	aSymbol == #mutableCell
		ifTrue: [
			^ 'the block is not clean: it captures a var cell of an outer scope, '
				, 'which cannot be shipped' ].
	aSymbol == #nonLocalReturn
		ifTrue: [ ^ 'the block is not clean: it contains a non-local return (^)' ].
	aSymbol == #notARuntimeBlock
		ifTrue: [ ^ 'the block is not a closure the runtime made over compiled code' ].
	^ 'the block cannot be taken apart or rebuilt (' , aSymbol printString , ')'
]

{ #category : #initialization }
CleanBlockError >> setReason: aSymbol [
	reason := aSymbol
]

{ #category : #accessing }
CleanBlockError >> reason [
	"Why the block was refused, a Symbol (see the class comment)."
	^ reason
]
