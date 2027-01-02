"The change journal's host primitives (PRIMITIVES.md; ADR-035 J.3, J.4, J.7; slice WS-RJ1), which manytalk mcp --project and manytalk serve --project --mcp grant and every other command refuses — to every process of the image: the journal is a record for recovery, not a boundary (an evaluation is remote code execution by design, ADR-035 D.1): the confined append to the project's journal file (append:line:sync:, fileAppend), the sources root's snapshot as a unit's manifest (snapshot:, sourcesSnapshot), the sources root compared with the last snapshot and the writes since (compare, sourcesCompare: the rewind's detection), the hash of what the host last wrote to a source file (writtenHashOf:, sourcesWritten), the start's record — the journal's path and cap, the next sequence number and unit, a recovery's report (recovery, journalRecovery: nil without a journal) — and an offered entry's lines (entry:, journalEntry). The answers that are JSON come as Strings, which the reader parses with Json; the host wrote them from the journal it validated, but a source they carry is still data, compiled under the session's rules and never evaluated for being there (J.3).

Which file is the journal, which directory the sources root and where the snapshots go is the host's decision: the journal is build/journal/journal.jsonl under the project, opened once at the start and capped (256 MiB), no symbolic link on its path; the store and the manifests are under build/journal/, owner-only (SECURITY.md). A refused or failed operation is an Error. The consumers are McpJournal (Mcp-Server), the recorder actor that appends, SourcesWriter (Web-Tools), which takes a unit's snapshot in its turn, and McpEndpoint, which reads the record, compares before each call and fetches an offered entry for its replay."
Class {
	#name : #SystemJournal,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #primitives }
SystemJournal class >> primAppend: aPathString line: aStringOrByteArray sync: anInteger [
	"fileAppend: the journal's size after the line; anInteger 1 syncs the file to its device, 0 does not."
	<primitive: #fileAppend>
	^ self error: 'cannot append to the change journal (manytalk mcp --project and serve --project --mcp grant it; one line, ending in a line feed, within its cap)'
]

{ #category : #primitives }
SystemJournal class >> primSnapshot: anInteger [
	<primitive: #sourcesSnapshot>
	^ self error: 'cannot take the sources root''s snapshot (manytalk mcp --project and serve --project --mcp grant it; a unit has one manifest)'
]

{ #category : #primitives }
SystemJournal class >> primCompare [
	<primitive: #sourcesCompare>
	^ self error: 'cannot compare the sources root (manytalk mcp --project and serve --project --mcp grant it)'
]

{ #category : #primitives }
SystemJournal class >> primCompareByWalk: aNumber [
	<primitive: #sourcesCompare>
	^ self error: 'cannot compare the sources root (manytalk mcp --project and serve --project --mcp grant it)'
]

{ #category : #primitives }
SystemJournal class >> primWritten: aPathString [
	<primitive: #sourcesWritten>
	^ self error: 'cannot read what the host wrote (manytalk mcp --project and serve --project --mcp grant it)'
]

{ #category : #primitives }
SystemJournal class >> primRecovery [
	<primitive: #journalRecovery>
	^ self error: 'cannot read the change journal''s record'
]

{ #category : #primitives }
SystemJournal class >> primEntry: anInteger [
	<primitive: #journalEntry>
	^ self error: 'cannot read an entry of the change journal (manytalk mcp --project and serve --project --mcp grant it)'
]

{ #category : #journal }
SystemJournal class >> append: aPathString line: aString sync: aBoolean [
	"Append aString — one line of JSON, ending in a line feed — to the journal at aPathString, the path the record named, synced to its device when aBoolean; answer the journal's size after it. An Error when the host refuses: no journal granted, another path, more than one line, the cap passed."
	^ self primAppend: aPathString line: aString sync: (aBoolean == true ifTrue: [ 1 ] ifFalse: [ 0 ])
]

{ #category : #journal }
SystemJournal class >> recovery [
	"The start's record as JSON text, or nil when no journal is granted (manytalk mcp without a project, every other command)."
	| bytes |
	bytes := [ self primRecovery ] on: Error do: [ :error | error return: nil ].
	bytes isNil ifTrue: [ ^ nil ].
	^ bytes asString
]

{ #category : #journal }
SystemJournal class >> entry: aSeq [
	"The lines of the offered entry aSeq as JSON text ({ seq, lines }), read from the journal and validated again by the host, or nil for a sequence number that was not offered."
	| bytes |
	bytes := self primEntry: aSeq.
	bytes isNil ifTrue: [ ^ nil ].
	^ bytes asString
]

{ #category : #sources }
SystemJournal class >> snapshot: aUnit [
	"Unit aUnit's snapshot of the sources root, as JSON text: { unit, manifest, files, bytes, stored } — every Tonel file hashed, each the store lacked copied into it, the manifest written."
	^ (self primSnapshot: aUnit) asString
]

{ #category : #sources }
SystemJournal class >> compare [
	"The sources root against the last snapshot and the image's writes since, as JSON text: { matches: true }, or { matches: false, changed, added, removed, more, unit } with the unit whose manifest the files are, or null."
	^ self primCompare asString
]

{ #category : #sources }
SystemJournal class >> compareByWalk: aNumberOrNil [
	"compare, by the walk over the files that the poll of the same call made (the walk of SystemSources diverged:texts:), so that one call goes over all files once. The host walks by itself where it has that walk no longer or has written a file since, and for nil."
	^ aNumberOrNil isNil ifTrue: [ self compare ] ifFalse: [ (self primCompareByWalk: aNumberOrNil) asString ]
]

{ #category : #sources }
SystemJournal class >> writtenHashOf: aRelativePath [
	"The SHA-256, in hexadecimal, of the bytes the host last wrote to aRelativePath (Package/File.class.st, relative to the sources root) in this process, or nil."
	| bytes |
	bytes := self primWritten: aRelativePath.
	bytes isNil ifTrue: [ ^ nil ].
	^ bytes asString
]
