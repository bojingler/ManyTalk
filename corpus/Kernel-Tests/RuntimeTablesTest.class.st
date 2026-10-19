"Runtime-shared tables changed by several processes at once (ADR-011 A.2, the M2 exit; ADR-015
H7). The symbol table: String >> asSymbol (the interpreter's intern) and Compiler evaluate: (the
live compiler's intern_symbol) insert into it under the heap's one symbol lock, which neither
holds across an allocation, so every name has exactly one Symbol whichever path and worker
interned it first. The subclass lists and the class table: a value class declared at run time is
published as a code modification — larger arrays allocated first, then the world stopped,
the current arrays re-read and extended, the code-modification epoch advanced — so no definition
loses another's entry. Under the parallel executor (manytalk test --parallel, the soak of
docs/conformance.md) the processes run on several workers at once; under the reference executor
they interleave by the seed. Every run uses fresh names (an identity hash in the prefix), so a
soak inserts new entries at every seed. The patterns live on the class side so that the spawned
blocks reach them without capturing the test case, which is process-owned."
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
