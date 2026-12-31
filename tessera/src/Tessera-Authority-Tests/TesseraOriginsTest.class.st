"The tree of the logs of a deployment's groups (TesseraOrigins; TESSERA §6.4.3; TM9's slice 9g8), against logs written out: a log here is the list of its entries, each a number that no other log has, and a group that was restored begins with the entries of the state that it goes on from."
Class {
	#name : #TesseraOriginsTest,
	#superclass : #TestCase,
	#category : 'Tessera-Authority-Tests'
}

{ #category : #tests }
TesseraOriginsTest >> testTheCasesOfARestoration [
	"Lineage 2 went on from entry 5 of lineage 1, lineage 3 from entry 20 of lineage 2, and lineage 4 from entry 7 of lineage 1."
	| origins five seven twenty four |
	five := { 1. 1. 5. #[5] }.
	seven := { 1. 1. 7. #[7] }.
	twenty := { 2. 2. 20. #[20] }.
	four := { 1. 1. 4. #[4] }.
	origins := TesseraOrigins of: { { 1. 1. nil }. { 2. 2. five }. { 3. 3. twenty }. { 4. 4. seven }. { 2. 9. { 1. 8. 3. #[8] } } }.
	{ { 1. 1 }. { 2. 2 }. { 3. 3 }. { 4. 4 } } do: [ :group | self assert: (origins doesLogOf: group goOnFrom: four) description: 'an earlier backup of the first' ].
	self assert: (origins partingOf: { 2. 2 } from: seven) equals: five.
	self deny: (origins doesLogOf: { 2. 2 } goOnFrom: seven).
	self assert: (origins partingOf: { 1. 1 } from: twenty) equals: five.
	self assert: (origins partingOf: { 3. 3 } from: five) equals: five.
	self assert: (origins partingOf: { 4. 4 } from: twenty) equals: five.
	self assert: (origins partingOf: { 3. 3 } from: { 2. 2. 25. #[25] }) equals: twenty.
	self assert: (origins partingOf: { 2. 9 } from: twenty) isNil.
	self assert: (origins partingOf: { 7. 7 } from: twenty) isNil.
	self assert: (origins doesState: twenty goOnFrom: four).
	self deny: (origins doesState: twenty goOnFrom: seven).
	self deny: (origins doesState: five goOnFrom: twenty)
]

{ #category : #tests }
TesseraOriginsTest >> testLogsByChance [
	"Two hundred deployments of up to eight groups; a state of a group lies where its own log begins or after that. A log goes on from a state where it begins with the state's entries; it parts from it where the first differing entry is."
	| random next var logs var begins var stateOf |
	random := Random seed: 91.
	next := [ :limit | random nextInt: limit ].
	logs := nil.
	begins := nil.
	stateOf := [ :one | (begins at: one) + (next value: (logs at: one) size - (begins at: one) + 1) - 1 max: 1 ].
	200 timesRepeat: [ | rows var entry origins |
		begins := OrderedCollection new.
		entry := 0.
		rows := OrderedCollection new.
		logs := OrderedCollection new.
		1 to: (next value: 7) + 1 do: [ :lineage | | from begun |
			from := (lineage = 1 or: [ (next value: 8) = 1 ]) ifTrue: [ nil ] ifFalse: [ | old |
				old := next value: lineage - 1.
				{ old. old + 10. stateOf value: old. (ByteArray with: lineage) } ].
			begun := from isNil ifTrue: [ #() asArray ] ifFalse: [ (logs at: from first) copyFrom: 1 to: (from at: 3) ].
			begins add: begun size.
			logs add: begun , ((1 to: (next value: 6)) collect: [ :i | entry := entry + 1 ]) asArray.
			rows add: { lineage. lineage + 10. from } ].
		origins := TesseraOrigins of: rows.
		1 to: logs size do: [ :one | 1 to: logs size do: [ :other | | state held common parting |
			state := { one. one + 10. stateOf value: one. #[0] }.
			held := (logs at: one) copyFrom: 1 to: (state at: 3).
			common := self common: held with: (logs at: other).
			parting := origins partingOf: { other. other + 10 } from: state.
			self assert: (parting isNil ifTrue: [ 0 ] ifFalse: [ parting at: 3 ]) equals: common.
			self assert: (origins doesLogOf: { other. other + 10 } goOnFrom: state) equals: common = held size.
			parting isNil ifFalse: [
				self assert: ((logs at: parting first) copyFrom: 1 to: common) equals: (held copyFrom: 1 to: common).
				self assert: (origins doesState: state goOnFrom: parting) ] ] ] ]
]

{ #category : #helpers }
TesseraOriginsTest >> common: someEntries with: otherEntries [
	"How many entries both begin with."
	| var count |
	count := 0.
	[ count < (someEntries size min: otherEntries size) and: [ (someEntries at: count + 1) = (otherEntries at: count + 1) ] ] whileTrue: [ count := count + 1 ].
	^ count
]
