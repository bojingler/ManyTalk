"Spike (c) of TM0, as tests: SpikeTce against the vectors of TESSERA's reproducibility part, edition 17 (spec/TESSERA-A1-edition-17-vectors.json): TCE-01 to TCE-14 encoded byte for byte and decoded back, TCE-BAD-01 to TCE-BAD-10 rejected by the decoder, the values VAL-01 to VAL-08 written as R2's arrays of a kind and its fields, and the request key KEY-01. The hex texts are copied from the vector file; the vectors' SHA-384 digests are not checked yet, since the image has no SHA-384 (TM1)."
Class {
	#name : #SpikeTceTest,
	#superclass : #TestCase,
	#category : 'Tessera-Spikes'
}

{ #category : #helpers }
SpikeTceTest >> assertVector: anId encodes: aValue as: aHexString [
	self
		assert: (SpikeTce encode: aValue) = (SpikeTce bytesFromHex: aHexString)
		description: anId , ' is not reproduced'
]

{ #category : #helpers }
SpikeTceTest >> oid [
	"The OID o1 of the vectors, 0x0A0000000000000000000000000001."
	^ #[0 10 0 0 0 0 0 0 0 0 0 0 0 0 0 1]
]

{ #category : #helpers }
SpikeTceTest >> tceVectors [
	"TCE-01 to TCE-14: their values and hex texts."
	| map |
	map := Dictionary new.
	map at: 3 put: 4; at: 1 put: 2.
	^ {
		{ 'TCE-01'. 0. '00' }.
		{ 'TCE-02'. 23. '17' }.
		{ 'TCE-03'. 24. '1818' }.
		{ 'TCE-04'. -1. '20' }.
		{ 'TCE-05'. (1 bitShift: 64) - 1. '1bffffffffffffffff' }.
		{ 'TCE-06'. 1 bitShift: 64. 'c249010000000000000000' }.
		{ 'TCE-07'. (1 bitShift: 64) negated. '3bffffffffffffffff' }.
		{ 'TCE-08'. (1 bitShift: 64) negated - 1. 'c349010000000000000000' }.
		{ 'TCE-09'. nil. 'f6' }.
		{ 'TCE-10'. false. 'f4' }.
		{ 'TCE-11'. true. 'f5' }.
		{ 'TCE-12'. #[]. '40' }.
		{ 'TCE-13'. { 1. { 2. 3 } }. '8201820203' }.
		{ 'TCE-14'. map. 'a201020304' } }
]

{ #category : #tests }
SpikeTceTest >> testTheDecoderRejectsWhatIsNotCanonical [
	"TCE-BAD-01 to TCE-BAD-10, each refused by the decoder itself, not by some other failure."
	#('1817' 'a203040102' '6161' 'f93c00' '9f01ff' 'c24101' 'c2420001' 'a201020103' 'c101' '0000')
		doWithIndex: [ :hex :index | | outcome |
			outcome := [ SpikeTce decode: (SpikeTce bytesFromHex: hex). 'accepted' ]
				on: Error
				do: [ :e | e return: e messageText ].
			self
				assert: (outcome beginsWith: 'TCE-1 refuses: ')
				description: 'TCE-BAD-' , index printString , ': ' , outcome ]
]

{ #category : #tests }
SpikeTceTest >> testTheRequestKeyIsReproduced [
	"KEY-01: [10, timelineId 1, homeId 7, callerIdentity 'caller-A', sessionId 1001, token 0001]."
	self
		assertVector: 'KEY-01'
		encodes: { 10. 1. 7. 'caller-A' utf8Encoded. 1001. #[0 1] }
		as: '860a01074863616c6c65722d411903e9420001'
]

{ #category : #tests }
SpikeTceTest >> testTheTceVectorsAreReproduced [
	self tceVectors do: [ :vector |
		self assertVector: (vector at: 1) encodes: (vector at: 2) as: (vector at: 3) ]
]

{ #category : #tests }
SpikeTceTest >> testTheTceVectorsDecodeToWhatEncodesThem [
	self tceVectors do: [ :vector | | bytes |
		bytes := SpikeTce bytesFromHex: (vector at: 3).
		self
			assert: (SpikeTce decode: bytes) = (vector at: 2)
			description: (vector at: 1) , ' does not decode to its value' ]
]

{ #category : #tests }
SpikeTceTest >> testTheValueVectorsAreReproduced [
	self assertVector: 'VAL-01' encodes: { 1. 65 } as: '82011841'.
	self assertVector: 'VAL-02' encodes: { 2. 'hi' utf8Encoded } as: '8202426869'.
	self assertVector: 'VAL-03' encodes: { 3. #count utf8Encoded } as: '820345636f756e74'.
	self assertVector: 'VAL-04' encodes: { 4. #[0 255] } as: '82044200ff'.
	self assertVector: 'VAL-05' encodes: { 5. { 1. { 3. #a utf8Encoded }. nil } } as: '8205830182034161f6'.
	self assertVector: 'VAL-06' encodes: { 6. self oid } as: '820650000a0000000000000000000000000001'.
	self assertVector: 'VAL-07' encodes: { 7. 1. self oid } as: '83070150000a0000000000000000000000000001'.
	self assertVector: 'VAL-08' encodes: { 8. 1. self oid. 42 } as: '84080150000a0000000000000000000000000001182a'
]
