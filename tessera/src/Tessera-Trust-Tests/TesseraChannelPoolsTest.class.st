"How many callers a process takes at a time (TesseraChannelPools; TESSERA §6.5.4, 'Open channels'; Appendix A, 'Channels and pending connections'), by the number of files and connections that it may have open."
Class {
	#name : #TesseraChannelPoolsTest,
	#superclass : #TestCase,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #tests }
TesseraChannelPoolsTest >> testAProcessKeepsWhatItNeedsItself [
	"160 are its own: 64 for its files, 64 for pending connections and 32 for channels with other roles. Callers get the rest, at most the profile's 1,024."
	#((nil 1024) (1048576 1024) (1184 1024) (1183 1023) (1024 864) (256 96) (176 16) (161 1) (160 0) (30 0)) do: [ :each |
		self assert: (TesseraChannelPools callersWithin: each first) equals: each last ]
]

{ #category : #tests }
TesseraChannelPoolsTest >> testAnOperatorIsToldWhereThereAreFewer [
	self assert: (TesseraChannelPools shortageWithin: nil) isNil.
	self assert: (TesseraChannelPools shortageWithin: 1184) isNil.
	self
		assert: (TesseraChannelPools shortageWithin: 1024)
		equals: 'takes 864 callers at a time, for it may open 1024 files and connections. 1024 callers need 1184 (ulimit -n)'
]

{ #category : #tests }
TesseraChannelPoolsTest >> testAProcessWithTooFewPlacesDoesNotStart [
	"It needs 16 callers' places beside its own, or as many as it was told to take."
	#((nil nil) (176 nil) (1048576 nil) (164 4) (1184 1024)) do: [ :each |
		TesseraChannelPools check: each first callers: each last ].
	#((175 nil '175' '176') (30 nil '30' '176') (163 4 '163' '164') (256 1024 '256' '1184')) do: [ :each | | words |
		words := [ TesseraChannelPools check: each first callers: (each at: 2). 'started' ] on: Error do: [ :e | e return: e messageText ].
		self assert: (words beginsWith: 'this process may open ' , (each at: 3) , ' files and connections and needs ' , each last , ', of them 160 for itself') description: words ]
]
