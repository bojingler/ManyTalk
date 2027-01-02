"The stdio channel of manytalk mcp through the stdioReadLine and stdioWriteLine primitives (PRIMITIVES.md; ADR-035 C.3, slice WS-MC1b): readLine answers the next line the host read from its input — a String, without its line end —, nil when none waits, a positive Integer, the line's length, for a line longer than the host takes (1 MiB), which the host dropped and the reader answers as a parse error, the input going on, or endMark once the input has ended (the client closed standard input, or SIGINT or SIGTERM arrived: the host's channel says so); writeLine: hands one message to the host's output, which writes it with a line feed. Rust moves the lines and nothing else: what they mean is the MCP endpoint's (Mcp-Server's McpStdio is my one consumer). Reading a line is an external input, writing one an external effect (section 30.1), refused inside a transaction before effect (section 16.6). The host grants the channel under manytalk mcp alone, and to one process: the one that serves the endpoint. Every other command, and every other process of a served image — an evaluation, a browser tab's session, a test —, is refused both primitives before effect, so that none forges a message to the client or takes one of its requests; a refused or failed operation is an Error, and so is a message holding a line end, which the stdio binding of MCP forbids (Json renders none)."
Class {
	#name : #SystemStdio,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #constants }
SystemStdio class >> endMark [
	"What readLine answers once the input has ended: an Integer, which is no line (a Symbol would be one: Symbol is a String)."
	^ 0
]

{ #category : #primitives }
SystemStdio class >> primReadLine [
	"The next line's bytes, nil when none waits, a SmallInteger — the length — for a line too long that the host dropped, an empty ByteArray at the end of the input, 0 where the host is to stop at once."
	<primitive: #stdioReadLine>
	^ self error: 'the stdio channel is not granted to this process (manytalk mcp grants it to the process that serves its endpoint alone)'
]

{ #category : #primitives }
SystemStdio class >> primWriteLine: aStringOrByteArray [
	<primitive: #stdioWriteLine>
	^ self error: 'cannot write a line to the stdio channel (manytalk mcp grants it to the process that serves its endpoint alone, and a line holds no line end)'
]

{ #category : #reading }
SystemStdio class >> readLine [
	"The next line as a String (its UTF-8 decoded, an invalid sequence as U+FFFD), nil when none waits, a positive Integer — its length — for a line too long that the host dropped, endMark (0) at the end of the input."
	| bytes |
	bytes := self primReadLine.
	bytes isNil ifTrue: [ ^ nil ].
	bytes isInteger ifTrue: [ ^ bytes ].
	bytes isEmpty ifTrue: [ ^ self endMark ].
	^ bytes asString
]

{ #category : #reading }
SystemStdio class >> stopsAtOnce [
	"Whether the input has ended by a signal, or because nobody reads the output any more, and not by its end alone. To be asked after the end: a line that waits would be taken."
	^ self primReadLine = 0
]

{ #category : #writing }
SystemStdio class >> writeLine: aString [
	"Hand aString, one message without a line end, to the host's output."
	self primWriteLine: aString.
	^ nil
]

{ #category : #writing }
SystemStdio class >> owes: anInteger [
	"Tell the host how many of the lines that I have taken are not done yet: no message, and nothing for the client. Once the input has ended and there is none, the time for the stop begins."
	self primWriteLine: anInteger.
	^ nil
]
