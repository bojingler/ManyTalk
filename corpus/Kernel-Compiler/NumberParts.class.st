"I am a numeric literal decomposed into its textual parts, the mirror of mt_syntax::lexer::NumberParts:
the literal's text, whether it is negative (a leading - or a - after r), its radix (2 to 36, 10
unless written with r), the integer digits, the digits after the point when there are any, the
exponent when written (a power of the radix applied to the mantissa, 2r1.1e2 = 6.0, read after e, d
or q; in an Integer 10000 at most, maxIntegerExponent) and the scale when an s suffix is present (its
explicit digits, or the number of fraction digits when omitted: 1.5s2, 1.25s, 3s). end is the byte
offset after the literal in the source the parts were scanned from.

kind classifies the literal as NumberParts::kind does: #scaledDecimal when a scale is present,
#float with a fraction or with a negative exponent that leaves a non-integral value (1e-3), and
#integer otherwise — an integer mantissa with a negative exponent stays an Integer when its trailing
zeros cover the exponent (100e-2 = 1), as in Pharo. integerValue is the exact Integer (a LargeInteger
when it does not fit a SmallInteger; nil for a float or scaled decimal); floatValue the binary64 the
Rust compiler gives the same text: in radix 10 the nearest double, computed exactly with Integers
(what str::parse::<f64> answers), in another radix the digit-by-digit floating accumulation of
NumberParts::float_value, reproduced operation by operation, powi included; scaledDecimalValue the
ScaledDecimal the Rust lowering builds (nil for one written with a radix or with a scale above
ScaledDecimal maxScale, 1000). No literal has both a scale and an exponent: an s after an exponent
is not scanned, so 1.5e2s2 is the Float 1.5e2 followed by the identifier s2, as in ANSI's grammar
and Pharo. The Scanner scans
numbers through scanBytes:from:ifInvalid: with the lexer's errors ('digit expected', 'invalid radix
'1' (2 to 36 allowed)', 'digit in base 16 expected after 'r'', 'exponent too large', 'exponent too
large (at most 10000 in an Integer)', 'scale too large'); parse: reads a whole text, as NumberParts::parse does, answering nil when the text is not
exactly one literal. 3sqrt is 3 sqrt: an s followed by a letter is no scale. I am a value; the
digit strings are Strings of ASCII digits and letters."
Class {
	#name : #NumberParts,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #text, #negative, #radix, #integerDigits, #fractionDigits, #exponent, #scale, #end ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
NumberParts class >> parse: aString [
	"The parts of aString when it is exactly one numeric literal (an optional - then a digit), nil
	otherwise (NumberParts::parse)."
	| bytes parts |
	bytes := aString asByteArray.
	bytes isEmpty ifTrue: [ ^ nil ].
	parts := self scanBytes: bytes from: 0 ifInvalid: [ :message :errorStart :errorEnd | ^ nil ].
	^ parts end = bytes size ifTrue: [ parts ] ifFalse: [ nil ]
]

{ #category : #'instance creation' }
NumberParts class >> scanBytes: aByteArray from: anOffset ifInvalid: aBlock [
	"Scan the numeric literal that starts at the 0-based byte offset anOffset of aByteArray (an
	optional - followed by a digit) as NumberParts::scan does, and answer the parts with the end
	offset; on a malformed literal answer the value of aBlock with the lexer's message and the
	error's start and end offsets."
	| intStart var pos var negative var radix var integerDigits var fractionDigits var exponent var scale parts |
	pos := anOffset.
	negative := (self byte: pos of: aByteArray) = 45.
	negative ifTrue: [ pos := pos + 1 ].
	intStart := pos.
	pos := self scanDigitsIn: aByteArray from: pos radix: 10.
	pos = intStart ifTrue: [ ^ aBlock value: 'digit expected' value: anOffset value: pos ].
	radix := 10.
	integerDigits := aByteArray decodeUtf8From: intStart + 1 to: pos.
	(self byte: pos of: aByteArray) = 114 ifTrue: [
		| radixValue digitsStart |
		radixValue := self valueOf: integerDigits upTo: 36.
		(radixValue between: 2 and: 36)
			ifFalse: [ ^ aBlock value: 'invalid radix ''' , integerDigits , ''' (2 to 36 allowed)' value: anOffset value: pos + 1 ].
		radix := radixValue.
		pos := pos + 1.
		(self byte: pos of: aByteArray) = 45 ifTrue: [ negative := negative not. pos := pos + 1 ].
		digitsStart := pos.
		pos := self scanDigitsIn: aByteArray from: digitsStart radix: radix.
		pos = digitsStart ifTrue: [
			^ aBlock value: 'digit in base ' , radix printString , ' expected after ''r''' value: anOffset value: pos ].
		integerDigits := aByteArray decodeUtf8From: digitsStart + 1 to: pos ].
	((self byte: pos of: aByteArray) = 46 and: [ self isDigitByte: (self byte: pos + 1 of: aByteArray) radix: radix ]) ifTrue: [
		| fractionStart |
		fractionStart := pos + 1.
		pos := self scanDigitsIn: aByteArray from: fractionStart radix: radix.
		fractionDigits := aByteArray decodeUtf8From: fractionStart + 1 to: pos ].
	(self isExponentMarker: (self byte: pos of: aByteArray)) ifTrue: [
		| exponentNegative digitsStart digitsEnd |
		exponentNegative := (self byte: pos + 1 of: aByteArray) = 45.
		digitsStart := exponentNegative ifTrue: [ pos + 2 ] ifFalse: [ pos + 1 ].
		digitsEnd := self scanDigitsIn: aByteArray from: digitsStart radix: 10.
		digitsEnd > digitsStart ifTrue: [
			| magnitude |
			magnitude := self valueOf: (aByteArray decodeUtf8From: digitsStart + 1 to: digitsEnd) upTo: 2147483647.
			magnitude > 2147483647 ifTrue: [ ^ aBlock value: 'exponent too large' value: anOffset value: digitsEnd ].
			exponent := exponentNegative ifTrue: [ magnitude negated ] ifFalse: [ magnitude ].
			pos := digitsEnd ] ].
	(exponent isNil and: [ (self byte: pos of: aByteArray) = 115 ]) ifTrue: [
		| digitsStart digitsEnd |
		digitsStart := pos + 1.
		digitsEnd := self scanDigitsIn: aByteArray from: digitsStart radix: 10.
		digitsEnd > digitsStart
			ifTrue: [
				| explicit |
				explicit := self valueOf: (aByteArray decodeUtf8From: digitsStart + 1 to: digitsEnd) upTo: 4294967295.
				explicit > 4294967295 ifTrue: [ ^ aBlock value: 'scale too large' value: anOffset value: digitsEnd ].
				scale := explicit.
				pos := digitsEnd ]
			ifFalse: [
				(Scanner isLetterAt: digitsStart inBytes: aByteArray) ifFalse: [
					scale := fractionDigits isNil ifTrue: [ 0 ] ifFalse: [ fractionDigits size ].
					pos := digitsStart ] ] ].
	parts := self basicNew
		setText: (aByteArray decodeUtf8From: anOffset + 1 to: pos)
			negative: negative
			radix: radix
			integerDigits: integerDigits
			fractionDigits: fractionDigits
			exponent: exponent
			scale: scale
			end: pos;
		complete.
	(exponent notNil and: [ exponent abs > self maxIntegerExponent and: [ parts kind == #integer ] ]) ifTrue: [
		^ aBlock
			value: 'exponent too large (at most ' , self maxIntegerExponent printString , ' in an Integer)'
			value: anOffset
			value: pos ].
	^ parts
]

{ #category : #scanning }
NumberParts class >> valueOf: digits upTo: aLimit [
	"The Integer that the decimal digits of a String write, and aLimit + 1 for each that is greater than
	aLimit: the reading ends there, however many digits follow."
	| var value |
	value := 0.
	digits do: [ :each |
		value := value * 10 + each digitValue.
		value > aLimit ifTrue: [ ^ aLimit + 1 ] ].
	^ value
]

{ #category : #scanning }
NumberParts class >> maxIntegerExponent [
	"The greatest magnitude of an integer literal's exponent (§1.11, which asks for 1000 at least;
	mt_syntax::lexer::MAX_INTEGER_EXPONENT). The value is exact, so a short text could name a number
	of two billion digits. The exponent counts in the literal's radix: 2r1e4096 is 2 raisedTo: 4096.
	A computed Integer has no such limit."
	^ 10000
]

{ #category : #scanning }
NumberParts class >> byte: anOffset of: aByteArray [
	"The byte at the 0-based offset, or -1 beyond the end."
	^ anOffset < aByteArray size ifTrue: [ aByteArray at: anOffset + 1 ] ifFalse: [ -1 ]
]

{ #category : #scanning }
NumberParts class >> digitValueOfByte: aByte [
	"The value of the byte as a digit of a radix up to 36 — 0-9, then A-Z and a-z as 10 to 35 —
	or nil (lexer::digit_value)."
	(aByte between: 48 and: 57) ifTrue: [ ^ aByte - 48 ].
	(aByte between: 65 and: 90) ifTrue: [ ^ aByte - 55 ].
	(aByte between: 97 and: 122) ifTrue: [ ^ aByte - 87 ].
	^ nil
]

{ #category : #scanning }
NumberParts class >> isDigitByte: aByte radix: aRadix [
	| value |
	value := self digitValueOfByte: aByte.
	^ value notNil and: [ value < aRadix ]
]

{ #category : #scanning }
NumberParts class >> isExponentMarker: aByte [
	"e, d or q introduce an exponent."
	^ aByte = 101 or: [ aByte = 100 or: [ aByte = 113 ] ]
]

{ #category : #scanning }
NumberParts class >> scanDigitsIn: aByteArray from: anOffset radix: aRadix [
	"The offset after the run of digits of aRadix that starts at anOffset (lexer::scan_digits)."
	| var pos |
	pos := anOffset.
	[ self isDigitByte: (self byte: pos of: aByteArray) radix: aRadix ] whileTrue: [ pos := pos + 1 ].
	^ pos
]

{ #category : #'float conversion' }
NumberParts class >> bitLengthOf: anInteger [
	"The number of bits of a positive Integer."
	^ anInteger highBit
]

{ #category : #'float conversion' }
NumberParts class >> floatOf: mantissa digits: digits scale: scale [
	"The Float nearest to mantissa * (10 raisedTo: scale), mantissa a natural number below
	10 raisedTo: digits. A text may name any exponent, so no power of ten is computed that the
	range of Float doesn't need: from 10 raisedTo: 309 on the value is infinite, and below
	10 raisedTo: -324, less than half of the smallest Float, it is 0. In between the calculation is
	exact and rounded once; where the mantissa and the power are exact Floats themselves, their
	product or quotient is that already."
	| power |
	mantissa = 0 ifTrue: [ ^ 0.0 ].
	scale > 308 ifTrue: [ ^ Float infinity ].
	digits + scale < -324 ifTrue: [ ^ 0.0 ].
	power := 10 raisedTo: scale abs.
	(mantissa <= 9007199254740992 and: [ scale abs <= 22 ]) ifTrue: [
		^ scale >= 0
			ifTrue: [ mantissa asFloat * power asFloat ]
			ifFalse: [ mantissa asFloat / power asFloat ] ].
	^ scale >= 0
		ifTrue: [ (mantissa * power) asFloat ]
		ifFalse: [ self quotientFloatOf: mantissa over: power ]
]

{ #category : #'float conversion' }
NumberParts class >> floatOfDigits: count at: digitAt scale: scale [
	"The Float nearest to the natural number of count decimal digits, times 10 raisedTo: scale. digitAt
	answers the value of the digit at an index from 1 to count.
	Its first maxFloatDigits digits decide, counted from the first that is not 0, and whether all that follow
	them are zeros. For a point half way between two Floats has fewer digits, so that none lies between the
	number and the one that has a single 1 in the place of all the rest. No Integer gets longer than that,
	however long the text is, and no step takes longer."
	| var first last var next mantissa digits |
	first := 1.
	[ first <= count and: [ (digitAt value: first) = 0 ] ] whileTrue: [ first := first + 1 ].
	first > count ifTrue: [ ^ 0.0 ].
	last := count min: first + self maxFloatDigits - 1.
	digits := last - first + 1.
	mantissa := Integer base: 10 digits: digits at: [ :index | digitAt value: first + index - 1 ].
	next := last + 1.
	[ next <= count and: [ (digitAt value: next) = 0 ] ] whileTrue: [ next := next + 1 ].
	next > count ifTrue: [ ^ self floatOf: mantissa digits: digits scale: scale + count - last ].
	^ self floatOf: mantissa * 10 + 1 digits: digits + 1 scale: scale + count - last - 1
]

{ #category : #'float conversion' }
NumberParts class >> maxFloatDigits [
	"How many digits of a decimal number's text a Float is computed from (floatOfDigits:at:scale:). The
	longest point half way between two Floats has 768."
	^ 800
]

{ #category : #'float conversion' }
NumberParts class >> quotientFloatOf: aNumerator over: aDenominator [
	"The binary64 nearest to aNumerator / aDenominator (two positive Integers), rounded to nearest
	even. The quotient is taken with at least 55 bits, two more than a Float holds, so that its
	lowest bit can stand for a remainder; Integer >> asFloat rounds it once, and the power of two
	scales the result exactly. Below the normal numbers the quotient is taken to 1076 binary places,
	two more than the smallest Float has, and the scaling is what rounds."
	| shift var quotient numerator remainder |
	aNumerator = 0 ifTrue: [ ^ 0.0 ].
	shift := ((55 + (self bitLengthOf: aDenominator) - (self bitLengthOf: aNumerator)) max: 0) min: 1076.
	numerator := aNumerator bitShift: shift.
	quotient := numerator // aDenominator.
	remainder := numerator \\ aDenominator.
	remainder = 0 ifFalse: [ quotient := quotient bitOr: 1 ].
	^ self scaleFloat: quotient asFloat downBy: shift
]

{ #category : #'float conversion' }
NumberParts class >> scaleFloat: aFloat downBy: anExponent [
	"aFloat / 2^anExponent, exactly: a division by a representable power of two never rounds while
	the result is a normal number."
	| var result var remaining |
	result := aFloat.
	remaining := anExponent.
	[ remaining > 1000 ] whileTrue: [
		result := result / (2 raisedTo: 1000) asFloat.
		remaining := remaining - 1000 ].
	^ result / (2 raisedTo: remaining) asFloat
]

{ #category : #'float conversion' }
NumberParts class >> floatPower: aFloat to: anInteger [
	"aFloat raised to the Integer anInteger by binary exponentiation in binary64 arithmetic, the
	reciprocal taken last for a negative exponent — the operations of f64::powi (compiler-rt's
	__powidf2), which NumberParts::float_value applies to a radix other than 10."
	| var result var base var remaining |
	result := 1.0.
	base := aFloat.
	remaining := anInteger abs.
	[ (remaining bitAnd: 1) = 1 ifTrue: [ result := result * base ].
	  remaining := remaining // 2.
	  remaining = 0 ] whileFalse: [ base := base * base ].
	^ anInteger < 0 ifTrue: [ 1.0 / result ] ifFalse: [ result ]
]

{ #category : #initialization }
NumberParts >> setText: aString negative: aBoolean radix: aRadix integerDigits: anIntegerString fractionDigits: aFractionString exponent: anExponent scale: aScale end: anEnd [
	text := aString.
	negative := aBoolean.
	radix := aRadix.
	integerDigits := anIntegerString.
	fractionDigits := aFractionString.
	exponent := anExponent.
	scale := aScale.
	end := anEnd
]

{ #category : #accessing }
NumberParts >> text [
	"The complete literal text."
	^ text
]

{ #category : #accessing }
NumberParts >> isNegative [
	^ negative
]

{ #category : #accessing }
NumberParts >> radix [
	^ radix
]

{ #category : #accessing }
NumberParts >> integerDigits [
	"The integer digits, a String in the radix."
	^ integerDigits
]

{ #category : #accessing }
NumberParts >> fractionDigits [
	"The digits after the point, a String, or nil."
	^ fractionDigits
]

{ #category : #accessing }
NumberParts >> exponent [
	"The exponent as written, an Integer, or nil."
	^ exponent
]

{ #category : #accessing }
NumberParts >> scale [
	"The scale of a scaled decimal, or nil."
	^ scale
]

{ #category : #accessing }
NumberParts >> end [
	"The byte offset after the literal in the bytes it was scanned from."
	^ end
]

{ #category : #classifying }
NumberParts >> kind [
	"#integer, #float or #scaledDecimal (NumberParts::kind)."
	scale notNil ifTrue: [ ^ #scaledDecimal ].
	fractionDigits notNil ifTrue: [ ^ #float ].
	(exponent notNil and: [ exponent < 0 ]) ifTrue: [
		^ self trailingZeros >= exponent negated ifTrue: [ #integer ] ifFalse: [ #float ] ].
	^ #integer
]

{ #category : #classifying }
NumberParts >> trailingZeros [
	"The number of trailing zero digits of the integer digits."
	| var count var index |
	count := 0.
	index := integerDigits size.
	[ index > 0 and: [ (integerDigits at: index) = $0 ] ] whileTrue: [
		count := count + 1.
		index := index - 1 ].
	^ count
]

{ #category : #converting }
NumberParts >> digitsValue [
	"The integer digits as an Integer of the radix."
	^ Integer base: radix digits: integerDigits size at: [ :index | (integerDigits at: index) digitValue ]
]

{ #category : #converting }
NumberParts >> integerValue [
	"The exact Integer the literal denotes, or nil when it is not an integer."
	| digits scaled |
	self kind == #integer ifFalse: [ ^ nil ].
	digits := self digitsValue.
	scaled := exponent isNil
		ifTrue: [ digits ]
		ifFalse: [
			exponent > 0
				ifTrue: [ LongArithmetic times: digits by: (radix raisedTo: exponent) ]
				ifFalse: [ LongArithmetic divide: digits by: (radix raisedTo: exponent negated) into: [ :quotient :rest | quotient ] ] ].
	^ negative ifTrue: [ scaled negated ] ifFalse: [ scaled ]
]

{ #category : #converting }
NumberParts >> scaledDecimalValue [
	"The ScaledDecimal the literal denotes, as mt_boot's scaled_decimal_value builds it (the
	administrator's decisions D175 and D176): the mantissa's exact value with the greater of the
	written scale and the number of fraction digits, ManyTalk's choice so that every literal's
	printString reads back, 1.50s2 being 3/2 with the scale 2 and 1.234s2 keeping its three digits
	with the scale 3. nil when the literal is no scaled decimal,
	is written with a radix or has a scale above ScaledDecimal maxScale, which the lowering
	refuses, the scale checked before any power of ten is computed."
	| fraction written digits |
	(self kind == #scaledDecimal and: [ radix = 10 ]) ifFalse: [ ^ nil ].
	fraction := fractionDigits isNil ifTrue: [ '' ] ifFalse: [ fractionDigits ].
	(scale max: fraction size) > ScaledDecimal maxScale ifTrue: [ ^ nil ].
	written := integerDigits , fraction.
	digits := Integer base: 10 digits: written size at: [ :index | (written at: index) digitValue ].
	^ ScaledDecimal
		numerator: (negative ifTrue: [ digits negated ] ifFalse: [ digits ])
		denominator: (10 raisedTo: fraction size)
		scale: (scale max: fraction size)
]

{ #category : #converting }
NumberParts >> floatValue [
	"The binary64 the Rust compiler gives the literal: the nearest double in radix 10, the
	digit-by-digit accumulation of NumberParts::float_value in another radix."
	^ radix = 10 ifTrue: [ self decimalFloatValue ] ifFalse: [ self radixFloatValue ]
]

{ #category : #converting }
NumberParts >> decimalFloatValue [
	"mantissa × 10^e rounded once to nearest even, however large the exponent is."
	| fraction whole magnitude |
	fraction := fractionDigits isNil ifTrue: [ '' ] ifFalse: [ fractionDigits ].
	whole := integerDigits size.
	magnitude := self class
		floatOfDigits: whole + fraction size
		at: [ :index |
			(index <= whole ifTrue: [ integerDigits at: index ] ifFalse: [ fraction at: index - whole ]) digitValue ]
		scale: (exponent isNil ifTrue: [ 0 ] ifFalse: [ exponent ]) - fraction size.
	^ negative ifTrue: [ magnitude negated ] ifFalse: [ magnitude ]
]

{ #category : #converting }
NumberParts >> radixFloatValue [
	"The floating accumulation of NumberParts::float_value for a radix other than 10, operation by
	operation: value * radix + digit per integer digit, place / radix and value + place * digit per
	fraction digit, then the powi of the radix."
	| radixFloat var value var place |
	radixFloat := radix asFloat.
	value := 0.0.
	integerDigits do: [ :each | value := value * radixFloat + each digitValue asFloat ].
	place := 1.0.
	fractionDigits isNil ifFalse: [
		fractionDigits do: [ :each |
			place := place / radixFloat.
			value := value + (place * each digitValue asFloat) ] ].
	value := value * (self class floatPower: radixFloat to: (exponent isNil ifTrue: [ 0 ] ifFalse: [ exponent ])).
	^ negative ifTrue: [ value negated ] ifFalse: [ value ]
]

{ #category : #printing }
NumberParts >> printOn: aStream [
	aStream nextPutAll: 'NumberParts('; nextPutAll: text; nextPut: $)
]
