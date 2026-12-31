"Runtime-shared tables changed by several processes at once (ADR-011 A.2, the M2 exit; ADR-015
H7). The symbol table: String >> asSymbol (the interpreter's intern) and Compiler evaluate: (the
live compiler's intern_symbol) insert into it under the heap's one symbol lock, which neither
holds across an allocation, so every name has exactly one Symbol whichever path and worker
interned it first. The subclass lists and the class table: a value class declared at run time is
published as a code modification — larger arrays allocated first, then the world stopped,
the current arrays re-read and extended, the code-modification epoch advanced — so no definition
loses another's entry. Under the parallel executor (manytalk test --parallel, the soak of
docs/maintain/conformance.md) the processes run on several workers at once; under the reference executor
they interleave by the seed. Every run uses fresh names (an identity hash in the prefix), so a
soak inserts new entries at every seed. The patterns live on the class side so that the spawned
blocks reach them without capturing the test case, which is process-owned.

Since slice WS-W2.3 the symbol table is weak on allocations (ADR-023 D.3): a collection drops a
Symbol nothing but the table holds, so a spelling interned again later answers a Symbol == to
every Symbol of that spelling and hashing alike (identityHash = hash, §1.1) — interning stays
unobservable but for RuntimeDiagnostics weakReferences' symbolsDropped. The table is hashed by
the Symbols' hash (ADR-038 B, slice WS-S1): a dropped Symbol leaves a tombstone in its slot and no
other entry moves. A table half full of Symbols and tombstones is rehashed into a fresh array
under the symbol lock in one critical section, the array alone allocated outside it, so that a
collection can never let a stale copy replace insertions made meanwhile. Two legs check it: a
Symbol only the table held dropped by a forced collection and interned again, and several
processes interning at once — held names and transient ones — while collections drop entries
between their insertions (run under MANYTALK_GC_STRESS=1 a collection falls at every
allocation; the Rust test the_symbol_table_grows_under_concurrent_interning_and_collector_stress
of mt-interp fills the table first, so that its workers rehash it)."
Class {
	#name : #RuntimeTablesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #patterns }
RuntimeTablesTest class >> intern: count namesAfter: prefix into: cells from: first [
	"Interns prefix , i printString for i from 1 to count twice — through asSymbol and through
	the compiler — and stores both Symbols in cells first + 2i - 2 and first + 2i - 1."
	1 to: count do: [ :i | | name |
		name := prefix , i printString.
		cells at: first + (2 * i) - 2 put: name asSymbol.
		cells at: first + (2 * i) - 1 put: (Compiler evaluate: '#' , name) ].
	^ count
]

{ #category : #patterns }
RuntimeTablesTest class >> hashesOfSymbolsAfter: prefix count: count [
	"Interns prefix , i printString for i from 1 to count and answers their hashes, holding none
	of the Symbols: once this method has returned only the symbol table holds them (ADR-023 D.3).
	With restricted Level 0's candidacy off (RuntimeDiagnostics withoutLevelZeroDo:), so that no
	speculative attempt keeps a snapshot of the frame that made them past it (ADR-022 D.5)."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		(1 to: count) collect: [ :i | (prefix , i printString) asSymbol hash ] ]
]

{ #category : #patterns }
RuntimeTablesTest class >> intern: n namesAfter: prefix into: cells from: first dropping: gone [
	"As intern:namesAfter:into:from:, and beside each name interns gone , i printString, which
	nothing holds, so that a collection drops it from the symbol table while the other processes
	intern (ADR-023 D.3); halfway through it forces one."
	1 to: n do: [ :i | | name |
		name := prefix , i printString.
		cells at: first + (2 * i) - 2 put: name asSymbol.
		(gone , i printString) asSymbol.
		i = (n // 2) ifTrue: [ RuntimeDiagnostics collectGarbage ].
		cells at: first + (2 * i) - 1 put: (Compiler evaluate: '#' , name) ].
	^ n
]

{ #category : #tests }
RuntimeTablesTest >> testASymbolOnlyTheTableHeldIsDroppedAndInternedAgain [
	"ADR-023 D.3 (slice WS-W2.3): a Symbol nothing but the symbol table holds is dropped by the
	next collection — RuntimeDiagnostics weakReferences counts it among symbolsDropped — and
	interning stays unobservable: each spelling interned again answers a Symbol == to every
	Symbol of its spelling, through asSymbol and through the compiler, with the hash its dropped
	predecessor had (identityHash = hash, §1.1)."
	| prefix before hashes |
	prefix := 'tablesDropped' , (Array new: 1) identityHash printString , 'x'.
	before := RuntimeDiagnostics weakReferences at: 3.
	hashes := RuntimeTablesTest hashesOfSymbolsAfter: prefix count: 20.
	RuntimeDiagnostics collectGarbage.
	self assert: (RuntimeDiagnostics weakReferences at: 3) - before >= 20.
	1 to: 20 do: [ :i | | spelling symbol |
		spelling := prefix , i printString.
		symbol := spelling asSymbol.
		self assert: symbol == (Compiler evaluate: '#' , spelling).
		self assert: symbol == spelling asSymbol.
		self assert: (hashes at: i) equals: symbol hash.
		self assert: symbol hash equals: symbol identityHash.
		self assert: spelling equals: symbol asString ]
]

{ #category : #tests }
RuntimeTablesTest >> testInterningAcrossCompactionsKeepsOneSymbolPerName [
	"ADR-023 D.3 (slice WS-W2.3): four processes intern names they hold and names nobody holds
	at once, and each forces a collection halfway, which drops the unheld Symbols between the
	others' insertions: every held name still has exactly one Symbol,
	whichever path and process interned it, and every unheld one is interned again as one."
	| processes names prefix transient cells futures |
	processes := 4.
	names := 8.
	prefix := ('tablesCompact' , (Array new: 1) identityHash printString , 'x') asSymbol.
	transient := 'tablesTransient' , (Array new: 1) identityHash printString , 'x'.
	cells := SharedStorage size: processes * names * 2 initial: nil.
	futures := (1 to: processes) collect: [ :k |
		[ RuntimeTablesTest
			intern: names
			namesAfter: prefix
			into: cells
			from: (k - 1) * names * 2 + 1
			dropping: transient , k printString , 'y' ] future ].
	futures do: [ :f | self assert: names equals: f value ].
	1 to: names do: [ :i | | expected |
		expected := (prefix , i printString) asSymbol.
		1 to: processes do: [ :k | | base |
			base := (k - 1) * names * 2.
			self assert: expected == (cells at: base + (2 * i) - 1).
			self assert: expected == (cells at: base + (2 * i)) ].
		1 to: processes do: [ :k | | again |
			again := (transient , k printString , 'y' , i printString) asSymbol.
			self assert: again == (Compiler evaluate: '#' , again asString) ] ]
]

{ #category : #tests }
RuntimeTablesTest >> testConcurrentInterningKeepsOneSymbolPerName [
	| processes names prefix cells futures |
	processes := 4.
	names := 12.
	prefix := ('tablesRace' , (Array new: 1) identityHash printString , 'x') asSymbol.
	cells := SharedStorage size: processes * names * 2 initial: nil.
	futures := (1 to: processes) collect: [ :k |
		[ RuntimeTablesTest intern: names namesAfter: prefix into: cells from: (k - 1) * names * 2 + 1 ] future ].
	futures do: [ :f | self assert: names equals: f value ].
	1 to: names do: [ :i | | expected |
		expected := (prefix , i printString) asSymbol.
		1 to: processes do: [ :k | | base |
			base := (k - 1) * names * 2.
			self assert: expected == (cells at: base + (2 * i) - 1).
			self assert: expected == (cells at: base + (2 * i)) ] ]
]

{ #category : #tests }
RuntimeTablesTest >> testConcurrentValueClassDefinitionsAreAllPublished [
	| prefix futures names |
	prefix := ('TablesRaceValue' , (Array new: 1) identityHash printString , 'x') asSymbol.
	futures := (1 to: 4) collect: [ :k |
		[ (ValueClass named: (prefix , k printString) asSymbol fields: #(a b)) name ] future ].
	names := futures collect: [ :f | f value ].
	self assert: 4 equals: names asSet size.
	names do: [ :name | | class |
		class := ValueObject subclasses detect: [ :each | each name == name ] ifNone: [ nil ].
		self assert: class notNil.
		self assert: (ValueObject class subclasses includes: class class).
		self assert: (RuntimeDiagnostics classTableIncludes: class).
		self assert: 2 equals: ((class fromFields: #(1 2)) instVarAt: 2) ]
]

{ #category : #tests }
RuntimeTablesTest >> testDefinitionsAndInterningInterleave [
	"Both kinds of change at once: definitions intern their metaclass names (the live compiler's
	path) while other processes intern through asSymbol."
	| prefix definitions interning cells |
	prefix := ('TablesMixed' , (Array new: 1) identityHash printString , 'x') asSymbol.
	cells := SharedStorage size: 2 * 10 * 2 initial: nil.
	definitions := (1 to: 2) collect: [ :k |
		[ (ValueClass named: (prefix , 'Class' , k printString) asSymbol fields: #(v)) name ] future ].
	interning := (1 to: 2) collect: [ :k |
		[ RuntimeTablesTest intern: 10 namesAfter: prefix into: cells from: (k - 1) * 20 + 1 ] future ].
	interning do: [ :f | self assert: 10 equals: f value ].
	definitions do: [ :f | | name class |
		name := f value.
		class := ValueObject subclasses detect: [ :each | each name == name ] ifNone: [ nil ].
		self
			assert: class notNil
			description: 'no subclass of ValueObject is named ' , name printString , ' (',
				(ValueObject subclasses select: [ :each | each name = name ]) size printString,
				' spelled so)'.
		self
			assert: class class superclass == ValueObject class
			description: 'the metaclass of ' , name printString , ' inherits from ',
				class class superclass printString.
		self
			assert: (ValueObject class subclasses includes: class class)
			description: 'ValueObject class does not list the metaclass of ' , name printString.
		self
			assert: (RuntimeDiagnostics classTableIncludes: class)
			description: 'the class table lacks ' , name printString ].
	1 to: 10 do: [ :i |
		1 to: 2 do: [ :k | | expected interned compiled |
			expected := (prefix , i printString) asSymbol.
			interned := cells at: (k - 1) * 20 + (2 * i) - 1.
			compiled := cells at: (k - 1) * 20 + (2 * i).
			self
				assert: expected == interned
				description: 'asSymbol answered ' , interned printString , ' for ',
					expected printString , ' (equal: ' , (expected = interned) printString , ')'.
			self
				assert: expected == compiled
				description: 'the compiler answered ' , compiled printString , ' for ',
					expected printString , ' (equal: ' , (expected = compiled) printString , ')' ] ]
]
