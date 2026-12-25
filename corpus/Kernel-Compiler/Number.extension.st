Extension { #name : #Number }

{ #category : #'*Kernel-Compiler' }
Number class >> readFrom: aStringOrStream [
	"The number written at the start of aStringOrStream, a String or a ReadStream of Characters
	read from its position (Pharo's; slice WS-L1a), in the syntax of a numeric literal and with the
	compiler's value for it (NumberParts, §3.5.2 of the ANSI standard): an optional -, the digits,
	a radix, a fraction part, an exponent, a scale — 42, -1.5, 16rFF, 2r1e4, 1.0e10, 1.50s2 (a
	ScaledDecimal, slice WS-L1a2). Separators before it are skipped, and a stream is left right
	after the number. InvalidArgument when no number is there, a stream left where it was; a
	scaled decimal written with a radix or with a scale above ScaledDecimal maxScale, which no
	literal can denote, is refused too, and so is an Integer with an exponent above 10000 (§1.11;
	NumberParts maxIntegerExponent). 1.5e2s2 reads as 1.5e2, leaving s2: a scale never follows an
	exponent."
	| stream start numberStart text parts |
	stream := aStringOrStream isString
		ifTrue: [ ReadStream on: aStringOrStream ]
		ifFalse: [ aStringOrStream ].
	start := stream position.
	[ stream atEnd not and: [ stream peek isSeparator ] ] whileTrue: [ stream next ].
	numberStart := stream position.
	text := String withAll: stream upToEnd.
	parts := NumberParts scanBytes: text asByteArray from: 0 ifInvalid: [ :message :errorStart :errorEnd |
		stream position: start.
		^ InvalidArgument signal: 'no number to read: ' , message ].
	parts kind == #scaledDecimal ifTrue: [ | scaled |
		scaled := parts scaledDecimalValue.
		scaled isNil ifTrue: [
			stream position: start.
			^ InvalidArgument signal: 'no number to read: a scaled decimal with a radix or a scale above ' , ScaledDecimal maxScale printString ].
		stream position: numberStart + parts end.
		^ scaled ].
	stream position: numberStart + parts end.
	^ parts kind == #integer ifTrue: [ parts integerValue ] ifFalse: [ parts floatValue ]
]
