"Sentences of the specification on values and literals (§1, §2) that no row of the conformance matrix asks for; see SentenceTest."
Class {
	#name : #SentencesOnValuesTest,
	#superclass : #SentenceTest,
	#category : 'Conformance-Sentences'
}

{ #category : #tests }
SentencesOnValuesTest >> testEqualityAndHash [
	"§1.4 to §1.8."
	self
		sentence: '§1.7.4 a value and an identity object are unequal without asking the application'
		program: [
			SentenceWrapper reset. SentenceWrapper new = 42. SentenceWrapper new = nil. SentenceWrapper new ~= 42.
			{ SentenceWrapper count. SentenceWrapper new ~= SentenceWrapper new. SentenceWrapper count } ]
		answers: '#(0 false 1)'.
	self
		sentence: '§1.7.4 a reflective send obeys the same rule'
		program: [
			| w |
			w := SentenceWrapper new. SentenceWrapper reset.
			{
				w perform: #= with: 42. w perform: #~= with: 42. SentenceWrapper count.
				w perform: #~= with: SentenceWrapper new. SentenceWrapper count } ]
		answers: '#(false true 0 false 1)'.
	self
		sentence: '§1.7.4 and a send to super'
		program: [
			| w |
			w := SentenceWrapper new.
			{
				w superNotEqual: SentenceWrapper new. w superNotEqual: 3. w superEqual: SentenceWrapper new.
				w superEqual: w. w superEqual: 3. w superSame: w } ]
		answers: '#(false true false true false #(true false true))'.
	self
		sentence: '§1.7.4 ~= needs true or false'
		program: [
			{
				SentenceOddEquality new = SentenceOddEquality new.
				SentenceTest errorOf: [ SentenceOddEquality new ~= SentenceOddEquality new ] } ]
		answers: '#(7 #Error)'.
	self
		sentence: '§1.7.4 a value class defines neither = nor hash by a method'
		program: [
			(#('= x ^ true' 'hash ^ 1') collect: [ :s |
				[
					SentencePoint addSelector: (s substrings first asSymbol) withMethod: (Compiler compile: s in: SentencePoint classified: #x).
					#ok ] on: Error do: [ :e | e return: e class name ] ]) asArray ]
		answers: '#(#ProtectedSemanticsError #ProtectedSemanticsError)'.
	self
		sentence: '§1.4 shared components are compared once'
		program: [
			| var p q |
			p := SentencePoint x: 1 y: 1 note: nil. 60 timesRepeat: [ p := SentencePoint x: p y: p note: p ].
			q := (1 to: 60) inject: (SentencePoint x: 1 y: 1 note: nil) into: [ :a :i | SentencePoint x: a y: a note: a ].
			{ p = q. p == q. p hash = q hash } ]
		answers: '#(true true true)'.
	self
		sentence: '§1.5 the IEEE comparisons stand beside ='
		program: [
			{
				(Float nan = Float nan). (Float nan ieeeEquals: Float nan) not. 0.0 ieeeEquals: -0.0.
				(Float nan ieeeLessThan: 1.0) not. (1.0 ieeeLessOrEqual: Float nan) not. Float nan isNaN.
				-0.0 isNegativeZero. 0.0 isNegativeZero not.
				(1.0 / 1.0e-320) isInfinite } ]
		answers: '#(true true true true true true true true true)'.
	self
		sentence: '§1.8.4 equal numbers of different kinds have one hash'
		program: [
			{
				1 hash = 1.0 hash. (1/2) hash = 0.5 hash. 0 hash = -0.0 hash. 1.5s1 hash = (3/2) hash.
				(2 raisedTo: 70) hash = (2 raisedTo: 70) asFloat hash.
				(2 raisedTo: 70) negated hash = (2 raisedTo: 70) negated asFloat hash } ]
		answers: '#(true true true true true true)'.
	self
		sentence: '§2.2 a hash that a transaction was told stays'
		program: [
			| r a |
			r := SharedRegion create.
			a := Transaction atomic: [ | o |
				o := r allocateDuring: [ SentenceThing new ].
				{ o. o identityHash. (SentencePoint x: o y: 1 note: 1) hash } ].
			{ (a at: 1) identityHash = (a at: 2). (SentencePoint x: (a at: 1) y: 1 note: 1) hash = (a at: 3) } ]
		answers: '#(true true)'.
	self
		sentence: '§1.2 a value is the same value in another process'
		program: [
			| v w |
			v := SentencePoint x: 1.5s2 y: -0.0 note: #(1 (2.0)). w := [ v ] future value.
			{ w == v. w x printString } ]
		answers: '#(true ''1.50s2'')'
]

{ #category : #tests }
SentencesOnValuesTest >> testLiterals [
	"§1.11."
	self
		sentence: '§1.11 text, symbols, characters and bytes'
		program: [
			{
				('ab' , 'c') == 'abc'. (#ab , 'c') asSymbol == #abc. ($a = 'a') not. (#abc = 'abc') not.
				('abc' = #abc) not. ($a = 97) not. (97 = $a) not. (nil = false) not.
				(String new: 3) class == 'abc' class. #[1 2] == #[1 2]. (#[1 2] = #(1 2)) not } ]
		answers: '#(true true true true true true true true true true true)'.
	self
		sentence: '§1.11 array literals'
		program: [
			{
				#(1 2) == #(1 2). #(1) = #(1.0). (#(1) == #(1.0)) not. (#($a) = 'a') not. (#() = '') not.
				(#(1 2) = {1. 2}) not. ({1. 2} = #(1 2)) not. #(x y) = #(#x #y). #(1 #(2)) == #(1 #(2)).
				(#(1 2) , #(3)) == #(1 2 3). #(nil true) first isNil. (#(1 2) collect: [ :e | e ]) ~= #(1 2) } ]
		answers: '#(true true true true true true true true true false true true)'.
	self
		sentence: '§1.11 an exponent is a power of the radix'
		program: [ { 1e3. 1e-3. 1000e-3. 16r1e2. 2r1e10. 1500e-2. 1500e-3 } ]
		answers: '#(1000 0.001 1 482 1024 15 1.5)'.
	self
		sentence: '§1.11 nobody makes a second nil, true or false'
		program: [
			{
				SentenceTest errorOf: [ nil class basicNew ]. SentenceTest errorOf: [ true class basicNew ].
				SentenceTest errorOf: [ nil copy == nil ifFalse: [ 1/0 ] ]. SentenceTest errorOf: [ nil class new ] } ]
		answers: '#(#ProtectedObjectError #ProtectedObjectError #none #Error)'.
	self
		sentence: '§1.11 a class is an identity object'
		program: [
			{
				(3 class isKindOf: IdentityObject). (nil class isKindOf: IdentityObject).
				(Error inheritsFrom: IdentityObject) } ]
		answers: '#(true true true)'
]
