"The rows of §34.3 on a block that a transfer carries out of a transaction (spec §18.5, 'Blocks in an
abortive transfer'; ADR-040 F.2). A block made before the transaction goes as itself. One made inside is
rebuilt: it has the same code, a binding from outside is the same binding, with its contents after the
rollback, and a binding from inside is a new one with the contents of the send, one for all operands of
the transfer. What an argument could not carry, such a block does not carry either: the send signals
TransactionBoundaryError before anything unwinds."
Class {
	#name : #ConformanceTransferredBlockTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceTransferredBlockTest >> pair [
	^ ConformanceTransactionalPair left: #entry right: #entry
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> run: aBlock in: aSymbol [
	"Evaluate aBlock in a transaction, or in a closed child of one, which the transfer leaves too."
	^ aSymbol == #child
		ifTrue: [ Transaction atomic: [ Transaction atomicNested: aBlock ] ]
		ifFalse: [ Transaction atomic: aBlock ]
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> refusalOf: aBlock [
	"The class name of the error aBlock signals, and whether anything had unwound when it did."
	| var unwound |
	unwound := false.
	^ [ [ aBlock value. #performed ] ensure: [ unwound := true ] ]
		on: Error
		do: [ :e | e return: { e class name asSymbol. unwound } ]
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> refused [
	^ { #TransactionBoundaryError. false }
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> fallback [
	^ #fallback
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> fallback: anObject [
	^ { #fallback. anObject }
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> leave: anException [
	"The block uses its receiver, and its home is my activation."
	anException retryUsing: [ self fallback ]
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> leaveWithoutMe: anException [
	"The block does not use its receiver."
	anException retryUsing: [ #replaced ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testAReplacementBlockThatUsesItsReceiverAlone [
	<conforms: 'F-34.3-393'>
	"§18.5: the transaction is abandoned, the literal is evaluated in place of the protected block, and
	its value is the value of the on:do: expression."
	#(#transaction #child) do: [ :way | | pair answer |
		pair := self pair.
		answer := [ Error signal: 'outside'. #late ] on: Error do: [ :e |
			self
				run: [
					[ pair left: #tentative. e retryUsing: [ self fallback ]. self class note: #wentOn ]
						ensure: [ self class note: #cleanup ] ]
				in: way.
			self class note: #wentOn ].
		self assert: #fallback equals: answer.
		self assert: #entry equals: pair left ].
	self assert: 2 equals: (self arrivalsAt: #cleanup).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testAReplacementBlockReadsWhatTheTransactionRead [
	<conforms: 'F-34.3-394'>
	<conforms: 'E-33.6-57'>
	"§18.5, §17.2: a temporary of the transaction's block has the contents of the send in the rebuilt
	block. The same variable in the handler block is a binding from outside: what the transaction
	assigned to it is discarded, so the replacement block reads what it held before, nil if nothing."
	#(#transaction #child) do: [ :way | | shared var answer |
		shared := SharedStorage size: 1 initial: #read.
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ | mode |
					mode := shared at: 1.
					e retryUsing: [ self fallback: mode ] ]
				in: way ].
		self assert: #fallback equals: answer first.
		self assert: #read equals: answer last.
		answer := [ Error signal: 'outside' ] on: Error do: [ :e | | var mode |
			self
				run: [
					mode := shared at: 1.
					e retryUsing: [ self fallback: mode ] ]
				in: way ].
		self assert: #fallback equals: answer first.
		self assert: nil equals: answer last.
		answer := [ Error signal: 'outside' ] on: Error do: [ :e | | var mode |
			mode := #before.
			self
				run: [ | read |
					read := shared at: 1.
					mode := read.
					e retryUsing: [ self fallback: mode -> read ] ]
				in: way ].
		self assert: #before equals: answer last key.
		self assert: #read equals: answer last value ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testWhatTheCapturedBindingHoldsIsFixedAtTheSend [
	"§18.5: neither the block that sends nor a cleanup block changes what the rebuilt block has; nested
	blocks and blocks with arguments reach the same bindings."
	#(#transaction #child) do: [ :way | | var answer |
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ | var mode text |
					mode := #sent.
					text := 'made ' , 'inside'.
					[ e return: [ :key | [ :other | { key. other. mode. text } ] ] ]
						ensure: [ mode := #cleanup ] ]
				in: way ].
		RuntimeDiagnostics collectGarbage.
		answer := (answer value: 1) value: 2.
		self assert: { 1. 2. #sent. 'made inside' } equals: answer ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testBlocksThatShareABindingShareTheRebuiltOne [
	"§18.5, §6.8.1: each block and each binding is rebuilt once. The blocks that a binding of the
	carried block holds come with it, and a block that refers to itself does so again."
	#(#transaction #child) do: [ :way | | operations |
		operations := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ | var count var countDown set get |
					count := 1.
					set := [ :n | count := n ].
					get := [ count ].
					countDown := nil.
					countDown := [ :n | n = 0 ifTrue: [ count ] ifFalse: [ countDown value: n - 1 ] ].
					e return: [ { set. get. countDown. get } ] ]
				in: way ].
		RuntimeDiagnostics collectGarbage.
		self assert: 1 equals: (operations value at: 2) value.
		(operations value at: 1) value: 5.
		self assert: 5 equals: (operations value at: 2) value.
		self assert: 5 equals: ((operations value at: 3) value: 10).
		self assert: (operations value at: 2) == (operations value at: 4) ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testABlockFromBeforeAndALiteralAsAnArgument [
	<conforms: 'F-34.3-396'>
	"§18.5: a replacement block that was made before the transaction goes as itself. A literal made
	inside is accepted as the argument of a restart beyond the boundary, whose block receives a block
	that evaluates with the value the literal captured."
	#(#transaction #child) do: [ :way | | pair before var answer |
		pair := self pair.
		before := [ { #before. pair left } ].
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self run: [ pair left: #tentative. e retryUsing: before. self class note: #wentOn ] in: way ].
		self assert: { #before. #entry } equals: answer.
		answer := [ self
				run: [ | text |
					text := 'made ' , 'inside'.
					[ pair left: #tentative. Error signal ] on: Error do: [ :e |
						e invokeRestart: #use with: [ { text. pair left } ].
						self class note: #wentOn ] ]
				in: way ]
			withRestart: #use
			do: [ :given |
				self deny: Transaction isActive.
				RuntimeDiagnostics collectGarbage.
				given value ].
		self assert: { 'made inside'. #entry } equals: answer ].
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testTwoArgumentsOfARestartShareATemporary [
	<conforms: 'F-34.3-397'>
	"§18.5, 'Blocks in an abortive transfer': the binding that two literals capture is rebuilt once for
	all arguments of the transfer. What one assigns afterwards the other reads, in both directions."
	#(#transaction #child) do: [ :way | | answer |
		answer := [ self
				run: [ | var count |
					count := 1.
					[ Error signal ] on: Error do: [ :e |
						e
							invokeRestart: #use
							withArguments: {
								[ :new | | old | old := count. count := new. old ].
								[ count := count + 1 ] } ] ]
				in: way ]
			withRestart: #use
			do: [ :exchange :increment |
				{ exchange value: 10. increment value. exchange value: 20. increment value } ].
		self assert: { 1. 11. 11. 21 } equals: answer ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testABlockFromOutsideGoesAsItself [
	"§18.5, 'A block from outside', §19.4: also where it hangs in a binding of a block made inside. Its
	bindings are the ones it had."
	#(#transaction #child) do: [ :way | | var count older var answer |
		count := 0.
		older := [ count := count + 1 ].
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self run: [ older value. e return: older ] in: way ].
		self assert: older == answer.
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self run: [ | kept | kept := older. kept value. e return: [ kept ] ] in: way ].
		self assert: older == answer value.
		self assert: 0 equals: count.
		self assert: 1 equals: answer value value.
		self assert: 1 equals: count ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testABlockRebuiltInTheEnclosingTransaction [
	"§18.5 at a closed child's boundary: the enclosing transaction, which goes on, has the block, and
	commits it with what it assigned to the block's bindings."
	| pair |
	pair := self pair.
	Transaction atomic: [ | next |
		next := [ Error signal: 'in the transaction' ] on: Error do: [ :e |
			Transaction atomicNested: [ | var count |
				count := 1.
				pair right: #child.
				e return: [ count := count + 1 ] ] ].
		next value.
		pair left: next ].
	RuntimeDiagnostics collectGarbage.
	self assert: 3 equals: pair left value.
	self assert: 4 equals: pair left value.
	self assert: #entry equals: pair right
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> returnFromMeIn: aSymbol [
	"The home of the replacement block is my activation, which was entered outside the transaction."
	[ Error signal: 'outside' ] on: Error do: [ :e |
		self run: [ e retryUsing: [ ^ #returned ] ] in: aSymbol ].
	^ #wentOn
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> leaveReturningFromMe: anException [
	"The home of the replacement block is my activation, which was entered inside the transaction."
	anException retryUsing: [ ^ #returned ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testTheHomeOfARebuiltBlock [
	"§18.5, §5.4: a home from outside is the same activation, still live after the transfer, so a ^
	returns from it. A home from inside has exited with the transaction, so a ^ signals CannotReturn."
	#(#transaction #child) do: [ :way | | answer |
		self assert: #returned equals: (self returnFromMeIn: way).
		answer := [ [ Warning signal: 'outside' ] on: Warning do: [ :w |
				self run: [ self leaveReturningFromMe: w ] in: way ] ]
			on: CannotReturn
			do: [ :e | e return: #cannotReturn ].
		self assert: #cannotReturn equals: answer ]
]

{ #category : #fixtures }
ConformanceTransferredBlockTest >> leaveAfterLookingAtMe: anException [
	"Somebody has asked for the context of my activation, which goes with the transaction."
	| here |
	here := thisContext selector.
	anException retryUsing: [
		RuntimeDiagnostics collectGarbage.
		(1 to: 2000) do: [ :i | Array new: 5 ].
		{ here. thisContext home } ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testTheContextOfTheHomeOfARebuiltBlock [
	"§28.1: the block sees which activation its home was, and that it has ended. The context that was asked for inside is gone with the scope, and the
	one that it gets now is found again."
	#(#transaction #child) do: [ :way |
		| seen home |
		seen := [ Warning signal: 'outside' ] on: Warning do: [ :w | self run: [ self leaveAfterLookingAtMe: w ] in: way ].
		home := seen at: 2.
		self assert: #leaveAfterLookingAtMe: equals: (seen at: 1).
		self assert: #leaveAfterLookingAtMe: equals: home selector.
		self deny: home isLive.
		RuntimeDiagnostics collectGarbage.
		self assert: #leaveAfterLookingAtMe: equals: home selector ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testTheReceiverOfARebuiltBlock [
	"§18.5: a receiver that the transaction allocated cannot leave it; one that the block does not use
	is not carried, so it does not matter where it was made."
	| answer |
	answer := [ Error signal: 'outside' ] on: Error do: [ :e |
		Transaction atomic: [ | fresh refusal |
			fresh := self class selector: #testTheReceiverOfARebuiltBlock.
			refusal := self refusalOf: [ fresh leave: e ].
			self class note: ('refusal' , refusal first , refusal last printString) asSymbol.
			fresh leaveWithoutMe: e ] ].
	self assert: #replaced equals: answer.
	self assert: 1 equals: (self arrivalsAt: #refusalTransactionBoundaryErrorfalse)
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testAReceiverThatIsABlockIsRebuilt [
	"§18.5, the table: the receiver is extracted as an argument is, and an argument may be a block."
	#(#transaction #child) do: [ :way | | answer |
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self run: [ | made | made := 'made ' , 'inside'. [ made ] conformanceRetryWithMe: e ] in: way ].
		self assert: 'made inside' equals: answer ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testABlockOfASafeCallable [
	"§18.5, §6.9.4: a block that the invocation of a safe callable made closes over the environment of
	the invocation, whose bindings are carried as others are."
	#(#transaction #child) do: [ :way | | answer |
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ | text maker |
					text := 'made ' , 'inside'.
					maker := [ :n | [ { n. text } ] ] asSafeCallable.
					e return: (maker value: 3) ]
				in: way ].
		RuntimeDiagnostics collectGarbage.
		self assert: { 3. 'made inside' } equals: answer value ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testWhatABlockCannotCarry [
	"§18.5, §19.5: the contents of a binding from inside go as an argument does. Of the objects a
	transaction made, a safe callable and an activation have an identity of their own (§6.9.2, §28.1),
	and a value that holds a block is no block. Each send is refused with nothing unwound, and the
	transaction goes on and commits. Made before it, they go as themselves."
	#(#transaction #child) do: [ :way | | pair refusals |
		pair := self pair.
		refusals := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ | fresh callable here block value |
					fresh := self pair.
					callable := [ 3 ] asSafeCallable.
					here := thisContext.
					block := [ 3 ].
					value := 1 -> block.
					pair left: #kept.
					{ self refusalOf: [ e return: [ fresh ] ].
					  self refusalOf: [ e return: [ [ [ fresh ] value ] value ] ].
					  self refusalOf: [ e return: [ callable ] ].
					  self refusalOf: [ e return: [ here ] ].
					  self refusalOf: [ e return: value ].
					  self refusalOf: [ e return: [ value ] ].
					  self refusalOf: [ e return: [ { block. value } ] ].
					  self refusalOf: [ e return: [ { value. block } ] ] } ]
				in: way ].
		self assert: 8 equals: refusals size.
		refusals do: [ :each | self assert: self refused equals: each ].
		self assert: #kept equals: pair left ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testWhatABlockCarriesFromOutside [
	"§19.4: the objects of testWhatABlockCannotCarry and a write-once binding (§4.9.3), which only code
	outside a transaction can make."
	| fresh callable binding here block value |
	fresh := self pair.
	callable := [ 3 ] asSafeCallable.
	binding := WriteOnce rule: [ 3 ].
	here := thisContext.
	block := [ 3 ].
	value := 1 -> block.
	#(#transaction #child) do: [ :way | | var answer |
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ | a b c d f g |
					a := fresh. b := callable. c := binding. d := here. f := block. g := value.
					e return: [ { a. b. c. d. f. g } ] ]
				in: way ].
		answer := answer value.
		{ fresh. callable. binding. here. block. value } doWithIndex: [ :each :i |
			self assert: each == (answer at: i) ] ]
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testAChainOfBlocks [
	"§18.5: 'reconstructed in the same way', however long the chain that the program made; the collector
	may run at every allocation of the extraction."
	| var chain var depth |
	chain := [ Error signal: 'outside' ] on: Error do: [ :e |
		Transaction atomic: [ | var link |
			link := 'made ' , 'inside'.
			1 to: 2000 do: [ :i | | inner | inner := link. link := [ :n | { i. inner } ] ].
			e return: link ] ].
	RuntimeDiagnostics collectGarbage.
	depth := 0.
	[ chain isKindOf: BlockClosure ] whileTrue: [ | pair |
		pair := chain value: 0.
		self assert: 2000 - depth equals: pair first.
		depth := depth + 1.
		chain := pair last ].
	self assert: 2000 equals: depth.
	self assert: 'made inside' equals: chain
]

{ #category : #tests }
ConformanceTransferredBlockTest >> testResignalAsLeavesATransaction [
	"§18.5, §5.5.4 (ANSI's resignalAs:): its block holds the replacement, which leaves the transaction
	if it was made before it, and cannot if the transaction made it."
	#(#transaction #child) do: [ :way | | pair replacement var answer |
		pair := self pair.
		replacement := Warning new messageText: 'replacement'.
		answer := [ [ Error signal: 'outside' ] on: Error do: [ :e |
				self run: [ pair left: #tentative. e resignalAs: replacement ] in: way ] ]
			on: Warning
			do: [ :w | w return: { w == replacement. pair left } ].
		self assert: { true. #entry } equals: answer.
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ pair left: #kept. self refusalOf: [ e resignalAs: (Warning new messageText: 'inside') ] ]
				in: way ].
		self assert: self refused equals: answer.
		self assert: #kept equals: pair left ]
]
