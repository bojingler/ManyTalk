"The MCP endpoint's transcript buffer (ADR-035 E.5; slice WS-MC1a): the endpoint subscribes one SharedQueue with the Transcript service when it starts and drains it into me, one buffer for every workspace, since the Transcript is the image's. I keep the latest pieces as { number. text }, numbered from 1 and never numbered again, up to limit characters in all (64 KiB by default), the oldest dropped first. since: answers the pieces after a cursor — a piece's number, 0 for all I keep — with the next cursor and how many pieces after the cursor were dropped before they were read. Process-owned: the endpoint's process is my one reader and writer."
Class {
	#name : #McpTranscript,
	#superclass : #IdentityObject,
	#instVars : [ 'pieces', 'last', 'held', 'limit' ],
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpTranscript class >> defaultLimit [
	"How many characters of transcript output the buffer keeps (ADR-035 E.5: 64 KiB)."
	^ 65536
]

{ #category : #'instance creation' }
McpTranscript class >> new [
	^ self limit: self defaultLimit
]

{ #category : #'instance creation' }
McpTranscript class >> limit: anInteger [
	"A buffer keeping at most anInteger characters (the tests make small ones)."
	^ self basicNew setLimit: anInteger
]

{ #category : #initialization }
McpTranscript >> setLimit: anInteger [
	pieces := OrderedCollection new.
	last := 0.
	held := 0.
	limit := anInteger
]

{ #category : #accessing }
McpTranscript >> cursor [
	"The number of the latest piece, 0 before the first: what since: answers after."
	^ last
]

{ #category : #accessing }
McpTranscript >> characters [
	"How many characters the buffer keeps."
	^ held
]

{ #category : #adding }
McpTranscript >> add: aString [
	"Keep aString as the next piece and drop the oldest beyond the limit; a piece longer than the limit keeps its last limit characters. Answers its number."
	| text |
	text := aString size > limit ifTrue: [ aString copyFrom: aString size - limit + 1 to: aString size ] ifFalse: [ aString ].
	last := last + 1.
	pieces addLast: { last. text }.
	held := held + text size.
	[ held > limit ] whileTrue: [ held := held - (pieces removeFirst at: 2) size ].
	^ last
]

{ #category : #reading }
McpTranscript >> since: aCursor [
	"{ pieces: [{ number, text }], next, dropped } after aCursor (0 for all that is kept): dropped counts the pieces after aCursor that the buffer no longer keeps."
	| found first |
	found := (pieces select: [ :each | (each at: 1) > aCursor ]) collect: [ :each |
		Dictionary new at: 'number' put: (each at: 1); at: 'text' put: (each at: 2); yourself ].
	first := pieces isEmpty ifTrue: [ last + 1 ] ifFalse: [ (pieces first at: 1) ].
	^ Dictionary new
		at: 'pieces' put: found asArray;
		at: 'next' put: last;
		at: 'dropped' put: ((first - 1 - aCursor) max: 0);
		yourself
]

{ #category : #reading }
McpTranscript >> since: aCursor limit: aLimit [
	"One page of the transcript after aCursor (the transcript tool; E.6): { text, from, next, more, dropped } — the text of the pieces that follow aCursor, joined, as many whole pieces as fit in aLimit characters (the first one alone cut to its first aLimit when it is longer), next the cursor of the last piece taken, more whether pieces follow it, dropped how many after aCursor the buffer no longer keeps."
	| out var next var more var taken first |
	out := StringBuilder new.
	next := aCursor.
	more := false.
	taken := 0.
	pieces do: [ :each |
		((each at: 1) > aCursor and: [ more not ]) ifTrue: [ | text |
			text := each at: 2.
			(next = aCursor or: [ taken + text size <= aLimit ])
				ifTrue: [
					out nextPutAll: (text size > aLimit ifTrue: [ text copyFrom: 1 to: aLimit ] ifFalse: [ text ]).
					taken := taken + (text size min: aLimit).
					next := each at: 1 ]
				ifFalse: [ more := true ] ] ].
	first := pieces isEmpty ifTrue: [ last + 1 ] ifFalse: [ (pieces first at: 1) ].
	^ Dictionary new
		at: 'text' put: out contents;
		at: 'from' put: aCursor;
		at: 'next' put: next;
		at: 'more' put: more;
		at: 'dropped' put: ((first - 1 - aCursor) max: 0);
		yourself
]

{ #category : #reading }
McpTranscript >> textSince: aCursor [
	"The text of the pieces after aCursor, joined."
	| out |
	out := StringBuilder new.
	pieces do: [ :each | (each at: 1) > aCursor ifTrue: [ out nextPutAll: (each at: 2) ] ].
	^ out contents
]
