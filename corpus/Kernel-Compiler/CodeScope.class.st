"I am one real scope under construction in the CodeGenerator (ADR-021 B.1; slice WS-B6.2), the
mirror of mt_compiler::codegen::Scope: the method, or a block that becomes a closure. I own the
temporary-slot table (temps, TempDecls in slot order), the frames of names visible in the inlined
regions being compiled (each an OrderedCollection of name -> slot Associations, looked up innermost
and latest first), the code being emitted (an OrderedCollection of bytes, patched for forward jumps
and turned into a ByteArray at the end), the literal frame with its deduplication keys (equal
literals share one slot, blocks never), the operand-stack bookkeeping (depth and maxDepth), the
captures of outer slots my code or a nested block uses — keyed by level and slot, each
{ level. slot. kind } with the capture kind the slot's kind implies (§6.8.3), sorted by (level,
slot) for the manifest —, whether self, an instance variable or super is used (usesSelf), whether a
^ occurs lexically inside (hasNlr), whether the code emitted so far has a non-local return, here or in
a nested block (returnsHome), the nesting of inlined loop bodies being compiled (loopDepth),
the count of hidden slots (limit#1) and the slots of assign-once bindings that their one statement
binds (assignOnce). An identity object of one compilation."
Class {
	#name : #CodeScope,
	#superclass : #IdentityObject,
	#instVars : [ 'isBlock', 'temps', 'frames', 'code', 'literals', 'literalKeys', 'depth', 'maxDepth', 'captures', 'usesSelf', 'hasNlr', 'returnsHome', 'loopDepth', 'hidden', 'assignOnce' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
CodeScope class >> block: aBoolean [
	"A fresh scope: a block's when aBoolean, else the method's."
	^ self new setBlock: aBoolean
]

{ #category : #initialization }
CodeScope >> setBlock: aBoolean [
	isBlock := aBoolean.
	temps := OrderedCollection new.
	frames := OrderedCollection with: OrderedCollection new.
	code := OrderedCollection new.
	literals := OrderedCollection new.
	literalKeys := Dictionary new.
	depth := 0.
	maxDepth := 0.
	captures := Dictionary new.
	usesSelf := false.
	hasNlr := false.
	returnsHome := false.
	loopDepth := 0.
	hidden := 0.
	assignOnce := Set new
]

{ #category : #accessing }
CodeScope >> isBlock [
	^ isBlock
]

{ #category : #accessing }
CodeScope >> temps [
	"The slot declarations, TempDecls in slot order."
	^ temps
]

{ #category : #accessing }
CodeScope >> frames [
	^ frames
]

{ #category : #accessing }
CodeScope >> code [
	"The bytes emitted so far."
	^ code
]

{ #category : #accessing }
CodeScope >> pc [
	"The offset the next instruction starts at."
	^ code size
]

{ #category : #accessing }
CodeScope >> bytecodes [
	"The code as a ByteArray."
	^ ByteArray withAll: code
]

{ #category : #accessing }
CodeScope >> literals [
	^ literals
]

{ #category : #accessing }
CodeScope >> literalKeys [
	^ literalKeys
]

{ #category : #accessing }
CodeScope >> depth [
	^ depth
]

{ #category : #accessing }
CodeScope >> depth: anInteger [
	depth := anInteger
]

{ #category : #accessing }
CodeScope >> maxDepth [
	^ maxDepth
]

{ #category : #accessing }
CodeScope >> adjustDepthPopping: pops pushing: pushes [
	"The stack effect of an emitted instruction."
	depth := depth - pops + pushes.
	maxDepth := maxDepth max: depth
]

{ #category : #accessing }
CodeScope >> usesSelf [
	^ usesSelf
]

{ #category : #accessing }
CodeScope >> markSelfUse [
	usesSelf := true
]

{ #category : #accessing }
CodeScope >> hasNlr [
	^ hasNlr
]

{ #category : #accessing }
CodeScope >> markNonLocalReturn [
	hasNlr := true
]

{ #category : #accessing }
CodeScope >> loopDepth [
	^ loopDepth
]

{ #category : #accessing }
CodeScope >> enterLoop [
	loopDepth := loopDepth + 1
]

{ #category : #accessing }
CodeScope >> leaveLoop [
	loopDepth := loopDepth - 1
]

{ #category : #accessing }
CodeScope >> nextHiddenNumber [
	hidden := hidden + 1.
	^ hidden
]

{ #category : #accessing }
CodeScope >> assignOnce [
	"The slots of the assign-once bindings their one statement binds."
	^ assignOnce
]

{ #category : #accessing }
CodeScope >> returnsHome [
	^ returnsHome
]

{ #category : #accessing }
CodeScope >> beReturningHome [
	returnsHome := true
]

{ #category : #frames }
CodeScope >> pushFrame [
	frames addLast: OrderedCollection new
]

{ #category : #frames }
CodeScope >> popFrame [
	frames removeLast
]

{ #category : #frames }
CodeScope >> currentFrame [
	^ frames last
]

{ #category : #frames }
CodeScope >> lookup: aSymbol [
	"The slot of the innermost, latest declaration of the name among my frames, or nil."
	frames reverseDo: [ :frame |
		frame reverseDo: [ :each | each key == aSymbol ifTrue: [ ^ each value ] ] ].
	^ nil
]

{ #category : #frames }
CodeScope >> lookupInCurrentFrame: aSymbol [
	"The slot of the name in the innermost frame alone, or nil (the duplicate check)."
	frames last reverseDo: [ :each | each key == aSymbol ifTrue: [ ^ each value ] ].
	^ nil
]

{ #category : #frames }
CodeScope >> declareName: aSymbol slot: anInteger [
	frames last addLast: aSymbol -> anInteger
]

{ #category : #captures }
CodeScope >> captureLevel: aLevel slot: aSlot kind: aKind [
	"Record that my code (or a nested block's) uses the slot aSlot of the scope aLevel levels out;
	answer whether that is new."
	| key |
	key := aLevel * 65536 + aSlot.
	(captures includesKey: key) ifTrue: [ ^ false ].
	captures at: key put: (Array with: aLevel with: aSlot with: aKind).
	^ true
]

{ #category : #captures }
CodeScope >> sortedCaptures [
	"The captures { level. slot. kind } sorted by level, then slot (a BTreeMap's order)."
	^ (captures keys asArray sorted: [ :a :b | a <= b ]) collect: [ :key | captures at: key ]
]
