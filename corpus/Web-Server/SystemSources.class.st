"The sources root's poll and the image's taking a file in (PRIMITIVES.md; ADR-035 K.7, K.8; the administrator's decision D140, K7 (a); slice WS-MV5), which the host serves under every sources root it grants — manytalk serve --project and --sources-dir, manytalk mcp --project — and every other command refuses. The host keeps each Tonel file's base, the bytes the image last read or wrote there: every file as it was when the image was built from them, then each of the image's writes, and each file the image took in (rebase:hash:). diverged: answers the files whose bytes differ from their bases, with the base's text and the text on disk — a hand edit, a checkout, Claude Code's own Edit of a Tonel file, another process's write —, which SourcesWriter (Web-Tools) cuts into chunks and compares with what the image holds; rebase:hash: makes a file the image took in its base again, unless it changed again meanwhile. The same bases are what the host compares a fileWrite with before it replaces a file: a file changed since is refused with a conflict, never overwritten (K.7). readOnly answers the process that writes the project, when this one serves it read-only (K6 (b)).

The answers are JSON Strings, which the reader parses with Json. A refused or failed operation is an Error. Std alone on the host's side (no file watcher, no foreign function, ADR-007): a poll is a directory listing and an lstat per file, a read and a hash where a size or a time differs."
Class {
	#name : #SystemSources,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #primitives }
SystemSources class >> primDiverged: anArrayOrNil [
	<primitive: #sourcesDiverged>
	^ self error: 'cannot poll the sources root (manytalk serve --project or --sources-dir, and manytalk mcp --project, grant it)'
]

{ #category : #primitives }
SystemSources class >> primRebase: aPathString hash: aHashString [
	<primitive: #sourcesRebase>
	^ self error: 'cannot take a source file in (manytalk serve --project or --sources-dir, and manytalk mcp --project, grant it; a Tonel file of a package, its path relative to the sources root)'
]

{ #category : #sources }
SystemSources class >> diverged: somePathsOrNil [
	"The files that differ from what the image last read or wrote — every one when somePathsOrNil is nil, else those of the paths it names (relative to the sources root, Package/File) —, as JSON text: { readOnly, files: [ { path, hash, base, disk } or { path, hash, unread: true } ], more }. hash is the file's SHA-256 now, nil for a file that is gone; base and disk the two texts, nil for no file. An Error when no sources root is granted."
	^ (self primDiverged: (somePathsOrNil isNil ifTrue: [ nil ] ifFalse: [ somePathsOrNil asArray ])) asString
]

{ #category : #sources }
SystemSources class >> rebase: aPathString hash: aHashString [
	"Make the file aPathString names — relative to the sources root — what the image took in, the bytes whose SHA-256 is aHashString ('absent' for a file the image took in as gone): true when the file holds them still, false when it changed again (the next poll shows it). An Error when no sources root is granted."
	^ (self primRebase: aPathString hash: aHashString) = 1
]

{ #category : #sources }
SystemSources class >> readOnly [
	"The process that writes the project when this one serves it read-only (ADR-035 K6 (b)), in words; nil when this one may write, or when no sources root is granted."
	| answer |
	answer := [ Json parse: (self diverged: #()) ] on: Error do: [ :error | error return: nil ].
	(answer isKindOf: Dictionary) ifFalse: [ ^ nil ].
	^ answer at: 'readOnly' ifAbsent: [ nil ]
]
