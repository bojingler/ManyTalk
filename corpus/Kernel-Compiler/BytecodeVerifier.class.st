"I verify a MethodModel before it is assembled (ADR-005; ADR-021 B.1, B.2), the mirror of
mt_bytecode::verifier rule for rule, so that the in-image compiler rejects what the Rust verifier
rejects with the same words — the verifier of record stays the Rust one, which compiledMethodAssemble
runs again before anything reaches the heap. Checked: the headers (numTemps equals the slots
declared, the first numArgs slots are the arguments and no later one is; a block's homeDepth is its
lexical depth and its home descriptor agrees with the method and with hasNonLocalReturn); the
decoding (every byte an instruction, ext prefixes well formed); the operands (literal indices in
range and of the right kind — a selector Symbol for a send, a BindingReference for the global
instructions, a BlockModel for createBlock, neither for pushLiteral —, temporary indices below
numTemps, outer accesses naming an existing enclosing scope and slot, receiver-variable indices
below the instance size when the caller knows it); the counts (a send, to super too, has the
arguments that its selector takes, createBlock copies no value); control flow (jump targets on instruction
boundaries inside the code, no reachable path falling off the end, returnMethod only in method code,
returnBlock and returnNonLocal only in block code); the stack (on every reachable path the depth
never negative or above maxStack, every join point reached with one depth); the immutable bindings of
ADR-004 (no store into an argument or binding slot, own or outer; popBindTemporary only into a
binding); the manifests (§6.8.3: exactly the outer slots and the self reference the block or a
nested block uses, each with the kind its slot implies and the right name, nothing unused); and
hasNonLocalReturn true exactly when a returnNonLocal occurs in the block or a nested one.

verify:instanceVariables: answers nil or the first VerifyError (unsignalled), check: signals it; the
error's text is the Rust VerifyError's Display. Pure (ADR-009 P8); BytecodeVerifierTest reproduces
the Rust verifier's fixtures, accepted and rejected alike."
Class {
	#name : #BytecodeVerifier,
	#superclass : #IdentityObject,
	#instVars : [ 'method', 'instanceVariableCount', 'path' ],
	#category : 'Kernel-Compiler'
}

{ #category : #verifying }
BytecodeVerifier class >> verify: aMethodModel [
	"nil when the model and every block it holds verify, else the VerifyError (unsignalled);
	receiver-variable indices unchecked (verify_method)."
	^ self verify: aMethodModel instanceVariables: nil
]

{ #category : #verifying }
BytecodeVerifier class >> verify: aMethodModel instanceVariables: aCountOrNil [
	"nil or the first VerifyError, receiver-variable indices checked against aCountOrNil when
	given (verify_method_with)."
	^ [ self new verify: aMethodModel instanceVariables: aCountOrNil. nil ] on: VerifyError do: [ :error | error return: error ]
]

{ #category : #verifying }
BytecodeVerifier class >> check: aMethodModel instanceVariables: aCountOrNil [
	"The model when it verifies; signals the VerifyError otherwise."
	^ self new verify: aMethodModel instanceVariables: aCountOrNil
]

{ #category : #verifying }
BytecodeVerifier >> verify: aMethodModel instanceVariables: aCountOrNil [
	method := aMethodModel.
	instanceVariableCount := aCountOrNil.
	path := OrderedCollection new.
	self verifyUnit: aMethodModel enclosing: #().
	^ aMethodModel
]

{ #category : #errors }
BytecodeVerifier >> fail: aKind pc: pcOrNil problem: aString [
	^ (VerifyError kind: aKind pc: pcOrNil path: self pathText problem: aString) signal
]

{ #category : #errors }
BytecodeVerifier >> pathText [
	^ [ :builder |
		path do: [ :each | builder print: each ] separatedBy: [ builder nextPut: $/ ].
		builder contents ] value: StringBuilder new
]

{ #category : #errors }
BytecodeVerifier >> textOf: decoded [
	^ MethodModel instructionText: decoded
]

{ #category : #units }
BytecodeVerifier >> verifyUnit: aUnit enclosing: aChain [
	"One code unit — the method or a BlockModel — with the temps of the method and of every
	enclosing block in aChain, outermost first; answers its dependencies { outer slots (a
	Dictionary keyed by level and slot). referencesSelf. hasNonLocalReturn } (Verifier::verify_unit)."
	| isBlock instructions boundaries deps nestedChain var nestedNlr |
	isBlock := aUnit isKindOf: BlockModel.
	self checkHeader: aUnit depth: aChain size.
	instructions := self decode: aUnit.
	boundaries := Set new.
	instructions do: [ :each | boundaries add: (each at: 1) ].
	deps := Array with: Dictionary new with: false with: false.
	instructions do: [ :each |
		| pc decoded mnemonic |
		pc := each at: 1.
		decoded := each at: 2.
		mnemonic := decoded at: 1.
		self checkOperands: aUnit enclosing: aChain pc: pc decoded: decoded deps: deps isBlock: isBlock.
		(Bytecodes isJump: mnemonic) ifTrue: [
			| target |
			target := Bytecodes jumpTargetOf: mnemonic distance: (decoded at: 2) next: (decoded at: 4).
			target isNil ifTrue: [ self fail: #JumpTarget pc: pc problem: (self textOf: decoded) , ' targets a position before the code' ].
			(boundaries includes: target) ifFalse: [
				self fail: #JumpTarget pc: pc problem: (self textOf: decoded) , ' targets ' , target printString , ', which is not an instruction' ] ] ].
	self checkStack: aUnit instructions: instructions.
	nestedChain := aChain copyWith: aUnit temps.
	nestedNlr := false.
	aUnit literals doWithIndex: [ :literal :index |
		(literal isKindOf: BlockModel) ifTrue: [
			| nested |
			path addLast: index - 1.
			nested := self verifyUnit: literal enclosing: nestedChain.
			path removeLast.
			(nested at: 1) keysAndValuesDo: [ :key :kind |
				| level |
				level := key // 65536.
				level >= 2 ifTrue: [ (deps at: 1) at: (level - 1) * 65536 + (key \\ 65536) put: kind ] ].
			(nested at: 2) ifTrue: [ deps at: 2 put: true ].
			literal hasNonLocalReturn ifTrue: [ nestedNlr := true ] ] ].
	isBlock ifTrue: [
		| expected actual |
		expected := aUnit hasNonLocalReturn.
		actual := (deps at: 3) or: [ nestedNlr ].
		expected = actual ifFalse: [
			self fail: #NonLocalReturnFlag pc: nil problem: 'contains_lexical_nlr is ' , expected printString , ' but the code says ' , actual printString ].
		self checkManifest: aUnit enclosing: aChain deps: deps.
		deps at: 3 put: actual ].
	^ deps
]

{ #category : #checks }
BytecodeVerifier >> checkHeader: aUnit depth: aDepth [
	aUnit temps size = aUnit numTemps ifFalse: [
		self fail: #Header pc: nil problem: 'num_temps is ' , aUnit numTemps printString , ' but ' , aUnit temps size printString , ' slots are declared' ].
	aUnit numArgs > aUnit numTemps ifTrue: [
		self fail: #Header pc: nil problem: 'num_args ' , aUnit numArgs printString , ' exceeds num_temps ' , aUnit numTemps printString ].
	aUnit temps doWithIndex: [ :temp :index |
		(temp kind == #argument) = (index - 1 < aUnit numArgs) ifFalse: [
			self fail: #Header pc: nil problem: 'slot ' , (index - 1) printString , ' (' , temp name asString , ') is ' , temp label , ' but the first ' , aUnit numArgs printString , ' slots are the arguments' ] ].
	(aUnit isKindOf: BlockModel) ifTrue: [
		| home |
		aUnit homeDepth = aDepth ifFalse: [
			self fail: #Header pc: nil problem: 'home_depth is ' , aUnit homeDepth printString , ' but the block is nested ' , aDepth printString , ' deep' ].
		home := aUnit manifest.
		home homeDepth = aUnit homeDepth ifFalse: [
			self fail: #Header pc: nil problem: 'home descriptor depth ' , home homeDepth printString , ' differs from home_depth ' , aUnit homeDepth printString ].
		home hasNonLocalReturn = aUnit hasNonLocalReturn ifFalse: [
			self fail: #Header pc: nil problem: 'home descriptor has_non_local_return differs from contains_lexical_nlr' ].
		(home homeClassName asString = method className asString and: [ home homeSelector asString = method selector asString ]) ifFalse: [
			self fail: #Header pc: nil problem: 'home descriptor names ' , home homeClassName asString , '>>' , home homeSelector asString , ' but the method is ' , method reference ] ]
]

{ #category : #checks }
BytecodeVerifier >> decode: aUnit [
	"Every instruction as { pc. decoded. next }, in order (Verifier::decode)."
	| out var pc bytes |
	out := OrderedCollection new.
	pc := 0.
	bytes := aUnit bytecodes.
	[ pc < bytes size ] whileTrue: [
		| decoded |
		decoded := Bytecodes decode: bytes at: pc.
		(decoded at: 1) == #error ifTrue: [ self fail: #Decode pc: pc problem: (decoded at: 2) ].
		out add: (Array with: pc with: decoded with: (decoded at: 4)).
		pc := decoded at: 4 ].
	^ out asArray
]

{ #category : #checks }
BytecodeVerifier >> checkLiteral: aUnit pc: pc index: anIndex accept: aBlock expected: aString [
	| literal |
	anIndex >= aUnit literals size ifTrue: [
		^ self fail: #LiteralIndex pc: pc problem: 'literal ' , anIndex printString , ' does not exist (' , aUnit literals size printString , ' literals)' ].
	literal := aUnit literals at: anIndex + 1.
	(aBlock value: literal) ifFalse: [
		^ self fail: #LiteralKind pc: pc problem: 'literal ' , anIndex printString , ' is ' , (self literalTextOf: literal) , ' but ' , aString , ' is required' ]
]

{ #category : #checks }
BytecodeVerifier >> literalTextOf: aLiteral [
	^ [ :builder | MethodModel printLiteral: aLiteral on: builder. builder contents ] value: StringBuilder new
]

{ #category : #checks }
BytecodeVerifier >> checkTemporary: aUnit pc: pc index: anIndex [
	anIndex >= aUnit temps size ifTrue: [
		^ self fail: #TemporaryIndex pc: pc problem: 'temporary ' , anIndex printString , ' does not exist (' , aUnit temps size printString , ' slots)' ]
]

{ #category : #checks }
BytecodeVerifier >> checkReceiverVariable: anIndex pc: pc [
	(instanceVariableCount notNil and: [ anIndex >= instanceVariableCount ]) ifTrue: [
		^ self fail: #ReceiverVariableIndex pc: pc problem: 'receiver variable ' , anIndex printString , ' does not exist (' , instanceVariableCount printString , ' instance variables)' ]
]

{ #category : #checks }
BytecodeVerifier >> outerSlotIn: aChain pc: pc level: aLevel index: anIndex [
	"The TempDecl an outer access names (Verifier::outer_slot)."
	| depth scope |
	depth := aChain size.
	(aLevel = 0 or: [ aLevel > depth ]) ifTrue: [
		^ self fail: #OuterScope pc: pc problem: 'scope level ' , aLevel printString , ' does not exist (the block is nested ' , depth printString , ' deep)' ].
	scope := aChain at: depth - aLevel + 1.
	anIndex >= scope size ifTrue: [
		^ self fail: #OuterScope pc: pc problem: 'temporary ' , anIndex printString , ' does not exist at scope level ' , aLevel printString , ' (' , scope size printString , ' slots)' ].
	^ scope at: anIndex + 1
]

{ #category : #checks }
BytecodeVerifier >> checkMutable: aTempDecl pc: pc what: aString [
	"ADR-004."
	aTempDecl isMutable ifFalse: [
		^ self fail: #ImmutableStore pc: pc problem: 'store into ' , aString , ' ' , aTempDecl name asString , ' which is an ' , aTempDecl label , ' (immutable binding)' ]
]

{ #category : #checks }
BytecodeVerifier >> checkSend: aUnit pc: pc decoded: decoded [
	"A send, whose selector literal is a Symbol that takes as many arguments as the send has
	(Verifier::check_send); numArgs answers -1 for the empty Symbol, which takes none."
	| literal takes |
	self checkLiteral: aUnit pc: pc index: (decoded at: 2) accept: [ :each | each isSymbol ] expected: 'a selector symbol'.
	literal := aUnit literals at: (decoded at: 2) + 1.
	takes := literal numArgs max: 0.
	takes = (decoded at: 3) ifFalse: [
		^ self fail: #Count pc: pc problem: (self textOf: decoded) , ' has ' , (decoded at: 3) printString , ' arguments but ' , (self literalTextOf: literal) , ' takes ' , takes printString ]
]

{ #category : #checks }
BytecodeVerifier >> checkOperands: aUnit enclosing: aChain pc: pc decoded: decoded deps: deps isBlock: isBlock [
	"The operands of one instruction, recording the dependencies it adds (Verifier::check_operands)."
	| mnemonic a b |
	mnemonic := decoded at: 1.
	a := decoded at: 2.
	b := decoded at: 3.
	(mnemonic == #pushReceiverVariable or: [ mnemonic == #storeReceiverVariable or: [ mnemonic == #popStoreReceiverVariable ] ]) ifTrue: [
		self checkReceiverVariable: a pc: pc.
		^ deps at: 2 put: true ].
	mnemonic == #pushSelf ifTrue: [ ^ deps at: 2 put: true ].
	mnemonic == #pushTemporary ifTrue: [ ^ self checkTemporary: aUnit pc: pc index: a ].
	(mnemonic == #storeTemporary or: [ mnemonic == #popStoreTemporary ]) ifTrue: [
		self checkTemporary: aUnit pc: pc index: a.
		^ self checkMutable: (aUnit temps at: a + 1) pc: pc what: 'temporary' ].
	mnemonic == #popBindTemporary ifTrue: [
		| slot |
		self checkTemporary: aUnit pc: pc index: a.
		slot := aUnit temps at: a + 1.
		slot kind == #binding ifFalse: [
			^ self fail: #InvalidBind pc: pc problem: 'popBindTemporary into ' , slot name asString , ' which is ' , (slot kind == #argument ifTrue: [ 'an argument' ] ifFalse: [ 'a temporary' ]) , ' (only bindings are bound)' ].
		^ self ].
	mnemonic == #pushOuterTemporary ifTrue: [
		| slot |
		slot := self outerSlotIn: aChain pc: pc level: a index: b.
		^ (deps at: 1) at: a * 65536 + b put: slot captureKind ].
	(mnemonic == #storeOuterTemporary or: [ mnemonic == #popStoreOuterTemporary ]) ifTrue: [
		| slot |
		slot := self outerSlotIn: aChain pc: pc level: a index: b.
		self checkMutable: slot pc: pc what: 'outer temporary'.
		^ (deps at: 1) at: a * 65536 + b put: slot captureKind ].
	mnemonic == #pushLiteral ifTrue: [
		^ self checkLiteral: aUnit pc: pc index: a
			accept: [ :literal | (literal isKindOf: BlockModel) not and: [ (literal isKindOf: BindingReference) not ] ]
			expected: 'a plain literal (blocks use createBlock, bindings use pushGlobal)' ].
	(mnemonic == #pushGlobal or: [ mnemonic == #storeGlobal or: [ mnemonic == #popStoreGlobal ] ]) ifTrue: [
		^ self checkLiteral: aUnit pc: pc index: a accept: [ :literal | literal isKindOf: BindingReference ] expected: 'a binding literal' ].
	mnemonic == #send ifTrue: [ ^ self checkSend: aUnit pc: pc decoded: decoded ].
	mnemonic == #superSend ifTrue: [
		self checkSend: aUnit pc: pc decoded: decoded.
		^ deps at: 2 put: true ].
	mnemonic == #createBlock ifTrue: [
		self checkLiteral: aUnit pc: pc index: a accept: [ :literal | literal isKindOf: BlockModel ] expected: 'a compiled block'.
		b = 0 ifFalse: [ ^ self fail: #Count pc: pc problem: (self textOf: decoded) , ' copies ' , b printString , ' values but a block copies none' ].
		^ self ].
	mnemonic == #returnMethod ifTrue: [
		isBlock ifTrue: [ ^ self fail: #InvalidReturn pc: pc problem: 'returnMethod inside a block (use returnBlock or returnNonLocal)' ].
		^ self ].
	mnemonic == #returnBlock ifTrue: [
		isBlock ifFalse: [ ^ self fail: #InvalidReturn pc: pc problem: 'returnBlock outside a block' ].
		^ self ].
	mnemonic == #returnNonLocal ifTrue: [
		isBlock ifFalse: [ ^ self fail: #InvalidReturn pc: pc problem: 'returnNonLocal outside a block' ].
		^ deps at: 3 put: true ].
	^ self
]

{ #category : #checks }
BytecodeVerifier >> checkStack: aUnit instructions: instructions [
	"Abstract interpretation of the stack depth over every reachable instruction
	(Verifier::check_stack)."
	| position depthAt worklist maxStack |
	instructions isEmpty ifTrue: [
		^ self fail: #FallsOffEnd pc: nil problem: 'the code is empty; a method or block ends with a return' ].
	position := Dictionary new.
	instructions doWithIndex: [ :each :index | position at: (each at: 1) put: index ].
	depthAt := Array new: instructions size.
	worklist := OrderedCollection with: (Array with: 1 with: 0).
	maxStack := aUnit maxStack.
	[ worklist notEmpty ] whileTrue: [
		| item index depth known |
		item := worklist removeLast.
		index := item at: 1.
		depth := item at: 2.
		known := depthAt at: index.
		(known notNil and: [ known ~= depth ]) ifTrue: [
			^ self fail: #InconsistentStackDepth pc: ((instructions at: index) at: 1) problem: 'reached with stack depth ' , known printString , ' and ' , depth printString ].
		known isNil ifTrue: [
			| entry pc decoded next effect afterPop after target |
			depthAt at: index put: depth.
			entry := instructions at: index.
			pc := entry at: 1.
			decoded := entry at: 2.
			next := entry at: 3.
			effect := Bytecodes stackEffectOf: (decoded at: 1) a: (decoded at: 2) b: (decoded at: 3).
			afterPop := depth - (effect at: 1).
			afterPop < 0 ifTrue: [
				^ self fail: #StackUnderflow pc: pc problem: (self textOf: decoded) , ' needs ' , (effect at: 1) printString , ' values but the stack holds ' , depth printString ].
			after := afterPop + (effect at: 2).
			after > maxStack ifTrue: [
				^ self fail: #StackOverflow pc: pc problem: (self textOf: decoded) , ' raises the stack depth to ' , after printString , ', above max_stack ' , maxStack printString ].
			target := Bytecodes jumpTargetOf: (decoded at: 1) distance: (decoded at: 2) next: next.
			target isNil ifFalse: [ worklist add: (Array with: (position at: target) with: after) ].
			(Bytecodes isTerminal: (decoded at: 1)) ifFalse: [
				(position includesKey: next)
					ifTrue: [ worklist add: (Array with: (position at: next) with: after) ]
					ifFalse: [ ^ self fail: #FallsOffEnd pc: pc problem: (self textOf: decoded) , ' falls off the end of the code' ] ] ] ]
]

{ #category : #checks }
BytecodeVerifier >> checkManifest: aBlockModel enclosing: aChain deps: deps [
	"The manifest lists exactly the dependencies the code and the nested blocks need
	(Verifier::check_manifest). An entry is looked up in a Set: a block may have thousands."
	| expected declared known needed missing extra |
	expected := OrderedCollection new.
	(deps at: 1) keysAndValuesDo: [ :key :kind |
		| level index |
		level := key // 65536.
		index := key \\ 65536.
		expected add: (ManifestModel entryNamed: ((aChain at: aChain size - level + 1) at: index + 1) name kind: kind level: level index: index) ].
	(deps at: 2) ifTrue: [ expected add: ManifestModel selfEntry ].
	declared := aBlockModel manifest entries.
	known := declared asSet.
	known size = declared size ifFalse: [ ^ self fail: #Manifest pc: nil problem: 'the manifest lists an entry twice' ].
	missing := self sortEntries: (expected reject: [ :each | known includes: each ]).
	missing isEmpty ifFalse: [
		^ self fail: #Manifest pc: nil problem: 'the manifest lacks ' , (self describeEntry: missing first) , ' which the block or a nested block uses' ].
	needed := expected asSet.
	extra := self sortEntries: (declared reject: [ :each | needed includes: each ]).
	extra isEmpty ifFalse: [
		^ self fail: #Manifest pc: nil problem: 'the manifest lists ' , (self describeEntry: extra first) , ' which the block does not use or misclassifies' ]
]

{ #category : #checks }
BytecodeVerifier >> describeEntry: anEntry [
	"kind name (level l, index i), the kind's words as the disassembler prints them."
	| kind |
	kind := anEntry at: 2.
	^ (kind == #immutableBinding ifTrue: [ 'immutable binding' ] ifFalse: [ kind == #mutableCell ifTrue: [ 'mutable cell' ] ifFalse: [ 'self' ] ])
		, ' ' , (anEntry at: 1) asString , ' (level ' , (anEntry at: 3) printString , ', index ' , (anEntry at: 4) printString , ')'
]

{ #category : #checks }
BytecodeVerifier >> sortEntries: aCollection [
	"Entries in CaptureEntry's Ord: name, kind, level, index — the first is the one the Rust
	verifier reports."
	^ aCollection asArray sorted: [ :a :b |
		(a at: 1) asString = (b at: 1) asString
			ifTrue: [
				(ManifestBuilder kindRank: (a at: 2)) = (ManifestBuilder kindRank: (b at: 2))
					ifTrue: [ (a at: 3) < (b at: 3) or: [ (a at: 3) = (b at: 3) and: [ (a at: 4) <= (b at: 4) ] ] ]
					ifFalse: [ (ManifestBuilder kindRank: (a at: 2)) < (ManifestBuilder kindRank: (b at: 2)) ] ]
			ifFalse: [ (a at: 1) asString < (b at: 1) asString ] ]
]
