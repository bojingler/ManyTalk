"I am an IEEE 754 binary64 number, an immediate value where the tagging scheme permits and a
boxed value otherwise; both are one representation to the #numeric domain (spec §1.8.4), and
every NaN is the one canonical NaN. Value equality and hashing follow the domain contract in
Number's comment: by the exact value the Float denotes, with 0.0 = -0.0 and every NaN equal to
every NaN so that = stays reflexive (§1.5); == is representation identity, so 0.0 == -0.0 is
false. The comparisons <, >, <= and >= are the domain's total order against any number, exact
across representations, NaN above every other number; the IEEE relations are ieeeEquals:,
ieeeLessThan: and ieeeLessOrEqual:, with isNaN, isInfinite and isNegativeZero. The four
arithmetic operations are primitives that fail for a non-Float argument and then coerce through
adaptToFloat:andSend:. The class side answers binary64's characterization (ANSI's
<floatCharacterization>; slice WS-L1a): radix, precision, emax, emin, denormalized, epsilon,
fmax, fmin, fminNormalized and fminDenormalized, the small ones computed from exact powers of two.
The literals 1.5, 1.0e10 and 2r1.1e2 denote Floats; infinity, negativeInfinity and nan are
class-side constants computed from them.
ieeeBytes answers my eight IEEE 754 binary64 bytes, most significant first, as a ByteArray, and
Float fromIeeeBytes: builds the Float of eight such bytes: the bytes of any NaN build the one
canonical NaN, whose bytes are 7FF8000000000000, and 0.0 and -0.0 keep their own. They are the
float data type of TESSERA's encoding, CBOR's binary64 item (ADR-T01 E.2, F row H9; TESSERA's
decision T12)."
Class {
	#name : #Float,
	#superclass : #Number,
	#kind : #value,
	#domain : #numeric,
	#type : #variableWord,
	#category : 'Kernel-Numbers'
}

{ #category : #'instance creation' }
Float class >> fromIeeeBytes: aByteArray [
	"The Float whose IEEE 754 binary64 bytes, most significant first, aByteArray holds: the
	inverse of ieeeBytes (ADR-T01 E.2, F row H9; T12). The bytes of any NaN, whatever its sign
	and payload, build the one canonical NaN; every other pattern builds its own Float, so
	(Float fromIeeeBytes: aFloat ieeeBytes) == aFloat for every Float. Anything but a ByteArray of
	eight bytes signals InvalidArgument before any effect."
	<primitive: #floatFromIeeeBytes>
	^ InvalidArgument signal: 'Float fromIeeeBytes: takes a ByteArray of 8 bytes'
]

{ #category : #constants }
Float class >> pi [
	^ 3.141592653589793
]

{ #category : #constants }
Float class >> e [
	^ 2.718281828459045
]

{ #category : #constants }
Float class >> infinity [
	^ 1.0e308 * 10.0
]

{ #category : #characterization }
Float class >> radix [
	"The radix of the representation, binary64's 2 (ANSI's <floatCharacterization>, §5.6.7)."
	^ 2
]

{ #category : #characterization }
Float class >> precision [
	"The digits of the radix in the significand, binary64's 53."
	^ 53
]

{ #category : #characterization }
Float class >> emax [
	"The largest exponent of a normalized Float, binary64's 1023."
	^ 1023
]

{ #category : #characterization }
Float class >> emin [
	"The smallest exponent of a normalized Float, binary64's -1022."
	^ -1022
]

{ #category : #characterization }
Float class >> denormalized [
	"Whether there are denormalized Floats (gradual underflow): binary64 has them."
	^ true
]

{ #category : #characterization }
Float class >> epsilon [
	"The difference between 1.0 and the next larger Float, 2^-52."
	^ 2.0 raisedTo: -52
]

{ #category : #characterization }
Float class >> fmax [
	"The largest finite Float, (2 - 2^-52) × 2^1023."
	^ (2.0 - self epsilon) * (2.0 raisedTo: 1023)
]

{ #category : #characterization }
Float class >> fminNormalized [
	"The smallest positive normalized Float, 2^-1022."
	^ 2.0 raisedTo: -1022
]

{ #category : #characterization }
Float class >> fminDenormalized [
	"The smallest positive denormalized Float, 2^-1074: a product of exact powers of two, no
	literal, which a reader might round."
	^ self fminNormalized * self epsilon
]

{ #category : #characterization }
Float class >> fmin [
	"The smallest positive Float, the denormalized fminDenormalized (ANSI §5.6.7)."
	^ self fminDenormalized
]

{ #category : #constants }
Float class >> negativeInfinity [
	^ self infinity negated
]

{ #category : #constants }
Float class >> nan [
	^ self infinity - self infinity
]

{ #category : #arithmetic }
Float >> + aNumber [
	<primitive: #floatArithmetic>
	^ aNumber adaptToFloat: self andSend: #+
]

{ #category : #arithmetic }
Float >> - aNumber [
	<primitive: #floatArithmetic>
	^ aNumber adaptToFloat: self andSend: #-
]

{ #category : #arithmetic }
Float >> * aNumber [
	<primitive: #floatArithmetic>
	^ aNumber adaptToFloat: self andSend: #*
]

{ #category : #arithmetic }
Float >> / aNumber [
	"IEEE division: a zero divisor gives an infinity or NaN, not ZeroDivide."
	<primitive: #floatArithmetic>
	^ aNumber adaptToFloat: self andSend: #/
]

{ #category : #arithmetic }
Float >> negated [
	^ self * -1.0
]

{ #category : #arithmetic }
Float >> abs [
	"My value without its sign, as IEEE 754 has it: 0.0 for -0.0 too, which is not below 0.0 (§1.8.4).
	NaN answers itself."
	^ self <= 0.0 ifTrue: [ 0.0 - self ] ifFalse: [ self ]
]

{ #category : #comparing }
Float >> < aNumber [
	"The total order of the numeric domain against any number (§1.8.4); the primitive fails for
	anything else."
	<primitive: #floatCompare>
	^ aNumber adaptToFloat: self andSend: #<
]

{ #category : #comparing }
Float >> > aNumber [
	"The total order of the numeric domain against any number (§1.8.4); the primitive fails for
	anything else."
	<primitive: #floatCompare>
	^ aNumber adaptToFloat: self andSend: #>
]

{ #category : #comparing }
Float >> <= aNumber [
	"The total order of the numeric domain against any number (§1.8.4); the primitive fails for
	anything else."
	<primitive: #floatCompare>
	^ aNumber adaptToFloat: self andSend: #<=
]

{ #category : #comparing }
Float >> >= aNumber [
	"The total order of the numeric domain against any number (§1.8.4); the primitive fails for
	anything else."
	<primitive: #floatCompare>
	^ aNumber adaptToFloat: self andSend: #>=
]

{ #category : #comparing }
Float >> ieeeEquals: aNumber [
	"The IEEE 754 equality relation (§1.5), separate from value equality."
	<primitive: #floatCompare>
	^ aNumber isNumber and: [ self ieeeEquals: aNumber asFloat ]
]

{ #category : #comparing }
Float >> ieeeLessThan: aNumber [
	"The IEEE 754 relation < (§1.5): false when a NaN is involved; -0.0 is not below 0.0."
	<primitive: #floatCompare>
	^ self ieeeLessThan: aNumber asFloat
]

{ #category : #comparing }
Float >> ieeeLessOrEqual: aNumber [
	"The IEEE 754 relation <= (§1.5): false when a NaN is involved."
	<primitive: #floatCompare>
	^ self ieeeLessOrEqual: aNumber asFloat
]

{ #category : #'mathematical functions' }
Float >> sqrt [
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> exp [
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> ln [
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> sin [
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> cos [
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> arcTan [
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> tan [
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> arcSin [
	"NaN outside -1 to 1."
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> arcCos [
	"NaN outside -1 to 1."
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> log [
	"The decimal logarithm: NaN for a negative receiver, negative infinity for zero."
	<primitive: #floatFunction>
	self primitiveFailed
]

{ #category : #'mathematical functions' }
Float >> degreesToRadians [
	"The receiver, an angle in degrees, in radians."
	^ self * (Float pi / 180.0)
]

{ #category : #'mathematical functions' }
Float >> radiansToDegrees [
	"The receiver, an angle in radians, in degrees."
	^ self * (180.0 / Float pi)
]

{ #category : #testing }
Float >> isFloat [
	^ true
]

{ #category : #testing }
Float >> isNaN [
	^ (self ieeeEquals: self) not
]

{ #category : #testing }
Float >> isInfinite [
	^ (self ieeeEquals: Float infinity) or: [ self ieeeEquals: Float negativeInfinity ]
]

{ #category : #testing }
Float >> isNegativeZero [
	"Whether I am -0.0 (§1.5): IEEE-equal to zero, with 1.0 divided by me negative infinity."
	^ (self ieeeEquals: 0.0) and: [ (1.0 / self) ieeeLessThan: 0.0 ]
]

{ #category : #testing }
Float >> isFinite [
	^ self isNaN not and: [ self isInfinite not ]
]

{ #category : #testing }
Float >> isZero [
	^ self ieeeEquals: 0.0
]

{ #category : #accessing }
Float >> sign [
	"-1, 0 or 1 by value; -0.0 answers 0 like 0.0. NaN answers 0: it is above every other number in
	their order (§1.8.4), and so not asked by that order here."
	(0.0 ieeeLessThan: self) ifTrue: [ ^ 1 ].
	(self ieeeLessThan: 0.0) ifTrue: [ ^ -1 ].
	^ 0
]

{ #category : #truncation }
Float >> truncated [
	"The Integer part, rounded toward zero; a LargeInteger when needed. Fails for NaN and the
	infinities."
	<primitive: #floatTruncated>
	^ self error: 'cannot truncate ', self printString
]

{ #category : #truncation }
Float >> rounded [
	"The nearest Integer, of two the one farther from zero: 2.5 gives 3, -2.5 gives -3, -0.0 gives 0. The
	part behind the point is exact, which a sum with 0.5 need not be: 0.49999999999999994 gives 0, and
	an Integer of 2 ** 52 or more itself. Fails for NaN and the infinities, as truncated does."
	| truncated |
	truncated := self truncated.
	^ (self - truncated asFloat) abs < 0.5 ifTrue: [ truncated ] ifFalse: [ truncated + self sign ]
]

{ #category : #truncation }
Float >> fractionPart [
	^ self - self truncated asFloat
]

{ #category : #truncation }
Float >> integerPart [
	"The receiver truncated toward zero, as a Float (ANSI §5.6.2.15; slice WS-L1a's fix — it
	answered an Integer): -2.5 gives -2.0, -0.5 -0.0 with the receiver's sign; an infinity and NaN
	answer themselves."
	| truncated |
	(self isNaN or: [ self isInfinite ]) ifTrue: [ ^ self ].
	truncated := self truncated asFloat.
	^ (truncated = 0.0 and: [ self < 0.0 or: [ self isNegativeZero ] ])
		ifTrue: [ 0.0 negated ]
		ifFalse: [ truncated ]
]

{ #category : #converting }
Float >> asFraction [
	"The exact rational the receiver denotes, a Fraction or an Integer (ANSI §5.6.2.4; Pharo's
	asExactFraction): the receiver doubled, exactly, until no fraction part is left, over the
	power of two. An infinity or NaN has none."
	| var scaled var exponent |
	(self isNaN or: [ self isInfinite ]) ifTrue: [ ^ self error: 'no exact fraction for ', self printString ].
	scaled := self.
	exponent := 0.
	[ scaled fractionPart = 0.0 ] whileFalse: [
		scaled := scaled * 2.0.
		exponent := exponent + 1 ].
	^ scaled truncated / (1 bitShift: exponent)
]

{ #category : #converting }
Float >> asFloat [
	^ self
]

{ #category : #converting }
Float >> ieeeBytes [
	"My eight IEEE 754 binary64 bytes, most significant first, as a fresh ByteArray: the sign bit,
	then the eleven exponent bits, then the 52 fraction bits, as CBOR's binary64 item carries them
	(ADR-T01 E.2, F row H9; T12). Every NaN is the one canonical NaN, whose bytes are
	#[16r7F 16rF8 0 0 0 0 0 0]; -0.0 begins with 16r80, 0.0 with 0."
	<primitive: #floatIeeeBytes>
	self primitiveFailed
]

{ #category : #coercing }
Float >> adaptToInteger: anInteger andSend: aSelector [
	^ anInteger asFloat perform: aSelector with: self
]

{ #category : #coercing }
Float >> adaptToFraction: aFraction andSend: aSelector [
	^ aFraction asFloat perform: aSelector with: self
]

{ #category : #coercing }
Float >> adaptToScaledDecimal: aScaledDecimal andSend: aSelector [
	"aScaledDecimal aSelector self: a Float makes the result a Float (D175)."
	^ aScaledDecimal asFloat perform: aSelector with: self
]

{ #category : #coercing }
Float >> adaptToFloat: aFloat andSend: aSelector [
	^ self error: 'float coercion failed for ', aSelector printString
]

{ #category : #printing }
Float >> printOn: aStream base: base [
	base = 10 ifFalse: [ ^ self error: 'Floats print in base 10 only' ].
	aStream nextPutAll: self shortestPrintString
]

{ #category : #printing }
Float >> shortestPrintString [
	"The shortest decimal String that reads back as the receiver (1.0, 0.1, 1.0e100,
	-0.0, Infinity, -Infinity, NaN)."
	<primitive: #floatPrintString>
	self primitiveFailed
]
