"The sources root's poll and the image's taking a file in (PRIMITIVES.md; ADR-035 K.7, K.8; the administrator's decision D140, K7 (a); slice WS-MV5), which the host serves under every sources root it grants — manytalk serve --project and --sources-dir, manytalk mcp --project — and every other command refuses. The host keeps each Tonel file's base, the bytes the image last read or wrote there: every file as it was when the image was built from them, then each of the image's writes, and each file the image took in (adopt:hash:). diverged:texts: answers the files whose bytes differ from their bases, their hashes and, asked for, the base's text and the text on disk — a hand edit, a checkout, Claude Code's own Edit of a Tonel file, another process's write —, which SourcesWriter (Web-Tools) cuts into chunks and compares with what the image holds; adopt:hash: makes what a file has now its base, where the image took it in or has what it says, unless it changed again meanwhile. The same bases are what the host compares a fileWrite with before it replaces a file: a file changed since is refused with a conflict, never overwritten (K.7). readOnly answers the process that writes the project, when this one serves it read-only (K6 (b)). Since slice WS-MV10 that floor changes while the image runs (K.7's take-over): when the writer ends this process may take writing over, and the poll's answer then names no writer — while the change journal the take-over opened waits for the image to start it, it says takingOver: true, until the image read the journal's start record (SystemJournal recovery) —; when another reader takes it over, the answer names that one.

The answers are JSON Strings, which the reader parses with Json. A refused or failed operation is an Error. Std alone on the host's side (no file watcher, no foreign function, ADR-007): a poll is a directory listing and an lstat per file, a read and a hash where a size or a time differs."
Class {
	#name : #SystemSources,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #primitives }
SystemSources class >> primDiverged: anArrayOrNil texts: anInteger [
	<primitive: #sourcesDiverged>
	^ self error: 'cannot poll the sources root (manytalk serve --project or --sources-dir, and manytalk mcp --project, grant it)'
]

{ #category : #primitives }
SystemSources class >> primRebase: aPathString hash: aHashString journal: anInteger [
	<primitive: #sourcesRebase>
	^ self error: 'cannot take a source file in (manytalk serve --project or --sources-dir, and manytalk mcp --project, grant it; a Tonel file of a package, its path relative to the sources root)'
]

{ #category : #sources }
SystemSources class >> pathsAtOnce [
	"How many paths a poll names at most: the host takes a list of 65536 at most, and one that is read in one go keeps the other processes waiting."
	^ 10000
]

{ #category : #sources }
SystemSources class >> diverged: somePathsOrNil texts: aBoolean [
	"The files that differ from what the image last read or wrote — every one when somePathsOrNil is nil, else those of the paths it names (relative to the sources root, Package/File) —, as JSON text: { readOnly, takingOver, files: [ { path, hash, baseHash } ], more } — takingOver since slice WS-MV10, true while a take-over's change journal waits for the image —, hash the file's SHA-256 now and baseHash its base's, nil for no file; with aBoolean each file also carries base and disk, the two texts (nil for no file) — for a few files and bytes a poll, the others deferred: true, counted in more —, or unread: true for a file that is no UTF-8 text. An Error when no sources root is granted."
	^ (self primDiverged: (somePathsOrNil isNil ifTrue: [ nil ] ifFalse: [ somePathsOrNil asArray ]) texts: (aBoolean == true ifTrue: [ 1 ] ifFalse: [ 0 ])) asString
]

{ #category : #sources }
SystemSources class >> adopt: aPathString hash: aHashString [
	"Make the bytes that the file aPathString names — relative to the sources root — has now, whose SHA-256 is aHashString ('absent' for a file gone), its base, and under a change journal what the rewind's detection expects (J.7): the image took the file in from disk (code.loadFromDisk), or has what it says already, in whatever form it is written. True when the file holds them still, false when it changed again (the next poll shows it). An Error when no sources root is granted."
	^ (self primRebase: aPathString hash: aHashString journal: 1) = 1
]

{ #category : #sources }
SystemSources class >> readOnly [
	"The process that writes the project when this one serves it read-only (ADR-035 K6 (b)), in words; nil when this one may write, or when no sources root is granted."
	| answer |
	answer := [ Json parse: (self diverged: #() texts: false) ] on: Error do: [ :error | error return: nil ].
	(answer isKindOf: Dictionary) ifFalse: [ ^ nil ].
	^ answer at: 'readOnly' ifAbsent: [ nil ]
]
