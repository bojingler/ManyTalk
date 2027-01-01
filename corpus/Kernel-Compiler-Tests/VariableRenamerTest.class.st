"Tests of VariableRenamer (ADR-021 C.4, D274): the places that mean the variable get its new name and every
other byte of the source stays; where the new name means something else, the reason."
Class {
	#name : #VariableRenamerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #support }
VariableRenamerTest >> rename: aSource with: someNames [
	^ VariableRenamer rename: aSource names: someNames ifImpossible: [ :why | '! ' , why ]
]

{ #category : #tests }
VariableRenamerTest >> testEveryPlaceThatMeansTheVariable [
	| pairs |
	pairs := { { #ceiling. #limit } }.
	{
		'ceiling ^ ceiling' -> 'ceiling ^ limit'.
		'ceiling: aNumber ceiling := aNumber' -> 'ceiling: aNumber limit := aNumber'.
		'fee	"of ceiling" ^ (ceiling * 2) max: ceiling' -> 'fee	"of ceiling" ^ (limit * 2) max: limit'.
		'all ^ { ceiling. [ ceiling ]. [ :each | each + ceiling ] }' -> 'all ^ { limit. [ limit ]. [ :each | each + limit ] }'.
		'show | text := ceiling printString | Transcript show: text; show: ceiling; cr' -> 'show | text := limit printString | Transcript show: text; show: limit; cr'.
		'text ^ ''ceiling'' , #ceiling , ceiling' -> 'text ^ ''ceiling'' , #ceiling , limit'.
		'größe ^ ''é€😀'' size + ceiling "é" + ceiling' -> 'größe ^ ''é€😀'' size + limit "é" + limit'.
		'none ^ 1' -> 'none ^ 1' } do: [ :each |
			self assert: each value equals: (self rename: each key with: pairs) ]
]

{ #category : #tests }
VariableRenamerTest >> testWhereTheNameIsHidden [
	"An argument, a temporary or a parameter of the old name is not the variable, in its scope alone."
	| pairs |
	pairs := { { #ceiling. #limit } }.
	self assert: 'with: ceiling ^ ceiling' equals: (self rename: 'with: ceiling ^ ceiling' with: pairs).
	self assert: 'both ^ [ :ceiling | ceiling ] value: limit' equals: (self rename: 'both ^ [ :ceiling | ceiling ] value: ceiling' with: pairs).
	self assert: 'inner [ | ceiling | ceiling := 1. ceiling ] value. ^ limit' equals: (self rename: 'inner [ | ceiling | ceiling := 1. ceiling ] value. ^ ceiling' with: pairs).
	"The new name hidden where nobody uses the variable stands in nobody's way."
	self assert: 'outer [ :limit | limit ] value: limit' equals: (self rename: 'outer [ :limit | limit ] value: ceiling' with: pairs)
]

{ #category : #tests }
VariableRenamerTest >> testSeveralNamesAtOnce [
	self
		assert: 'swap ^ { right. left. middle }'
		equals: (self rename: 'swap ^ { left. right. center }' with: { { #left. #right }. { #right. #left }. { #center. #middle } })
]

{ #category : #tests }
VariableRenamerTest >> testWhatIsImpossible [
	| pairs |
	pairs := { { #ceiling. #limit } }.
	self assert: '! has an argument or a temporary that is called `limit`' equals: (self rename: 'atMost: limit ^ ceiling min: limit' with: pairs).
	self assert: '! has an argument or a temporary that is called `limit`' equals: (self rename: 'deep ^ [ :limit | [ ceiling ] value ] value: 1' with: pairs).
	self assert: '! uses something else that is called `limit`' equals: (self rename: 'other ^ ceiling + limit' with: pairs)
]
