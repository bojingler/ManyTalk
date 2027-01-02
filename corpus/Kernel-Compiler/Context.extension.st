Extension { #name : #Context }

{ #category : #'*Kernel-Compiler' }
Context >> sourceRange [
	"Where the activation is in its source (spec §28.1): the characters, an Interval, of the method's sourceCode that are the
	expression it evaluates. Of an activation that has ended or is another process's, nobody knows where it is or was last: the whole method or block
	that it is a run of. nil where the method has no source, or the source is no longer the code's. The method is compiled again for each answer
	(SourcePositions)."
	^ ([ self isLive ] on: OwnershipError do: [ :error | error return: false ])
		ifTrue: [ SourcePositions rangeIn: self method before: self pc ]
		ifFalse: [ SourcePositions rangeOf: self method ]
]

{ #category : #'*Kernel-Compiler' }
Context >> sourceText [
	"What stands at sourceRange, as it is written: the expression that is evaluated, or the whole method or block. Or nil."
	| range |
	range := self sourceRange.
	range isNil ifTrue: [ ^ nil ].
	^ self homeMethod sourceCode copyFrom: range first to: range last
]

{ #category : #'*Kernel-Compiler' }
Context >> indexOfVariable: aSymbol [
	"The index for tempAt: of the variable that aSymbol means where I am in my source, or nil."
	^ SourcePositions indexOf: aSymbol in: self method before: self pc
]
