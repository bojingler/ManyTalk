Extension { #name : #BlockClosure }

{ #category : #'*Conformance-Transactions' }
BlockClosure >> conformanceRetryWithMe: anException [
	"A block literal whose receiver is a block (§18.5; ConformanceTransferredBlockTest)."
	anException retryUsing: [ self value ]
]
