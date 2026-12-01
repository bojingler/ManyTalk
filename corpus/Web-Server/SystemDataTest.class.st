"The data directory of the branch TESSERA (ADR-T01 F row H5; slice tessera-hood-data) on real files, under the scratch directory manytalk test grants every run: an append and a read of it, a listing, a delete, an atomic replace that leaves no temporary file, a truncate of a torn tail, and the paths, offsets, counts and bytes refused before the host is asked. The run's tests and seeds share the directory, so each test works in a directory of its own, named after it, and removes its files first and last (clear:); the empty directories stay until the run ends and removes the whole. Under a command that grants no data directory — manytalk run without --data-dir, serve, mcp, a test run from the browser — every test skips. What the host refuses on its own side — a symbolic link on the path, a directory where the file belongs — is mt-net's to test (crates/mt-net/tests/data.rs), since the image can make neither."
Class {
	#name : #SystemDataTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #running }
SystemDataTest >> setUp [
	SystemData isGranted ifFalse: [ self skip: 'no data directory is granted (manytalk test grants a scratch one, manytalk run --data-dir one)' ]
]

{ #category : #support }
SystemDataTest >> clear: aDirectory [
	"Delete every file under aDirectory, at any depth, so that a seed starts from what an earlier seed left as from nothing; directories stay."
	(SystemData list: aDirectory) do: [ :entry |
		| path |
		path := aDirectory, '/', entry key.
		entry value
			ifTrue: [ self clear: path ]
			ifFalse: [ SystemData delete: path ] ]
]

{ #category : #support }
SystemDataTest >> in: aDirectory do: aBlock [
	"Evaluate aBlock in aDirectory cleared, and clear it again afterwards whatever happens."
	self clear: aDirectory.
	^ [ aBlock value ] ensure: [ self clear: aDirectory ]
]

{ #category : #support }
SystemDataTest >> bytes: aString [
	^ aString utf8Encoded
]

{ #category : #support }
SystemDataTest >> nameOf: aSize [
	"A name of aSize x's."
	| builder |
	builder := StringBuilder new.
	1 to: aSize do: [ :index | builder nextPut: $x ].
	^ builder contents
]

{ #category : #tests }
SystemDataTest >> testAnAppendIsReadBack [
	"Appends make the file and its directory and answer the new size, with sync and without; a read answers the range asked for, shorter at the end of the file and empty from its end on."
	self in: 'appendRead' do: [
		self assert: (SystemData sizeOf: 'appendRead/log/0001') isNil.
		self assert: (SystemData append: 'appendRead/log/0001' bytes: (self bytes: 'first') sync: true) equals: 5.
		self assert: (SystemData append: 'appendRead/log/0001' bytes: '-second' sync: false) equals: 12.
		self assert: (SystemData sizeOf: 'appendRead/log/0001') equals: 12.
		self assert: (SystemData read: 'appendRead/log/0001' from: 0 count: 12) equals: (self bytes: 'first-second').
		self assert: (SystemData read: 'appendRead/log/0001' from: 6 count: 100) equals: (self bytes: 'second').
		self assert: (SystemData read: 'appendRead/log/0001' from: 12 count: 4) isEmpty.
		self assert: (SystemData read: 'appendRead/log/0001' from: 1000 count: 4) isEmpty.
		self assert: (SystemData read: 'appendRead/log/0001' from: 2 count: 0) isEmpty.
		self assert: ((SystemData read: 'appendRead/log/0001' from: 0 count: 5) isKindOf: ByteArray) ]
]

{ #category : #tests }
SystemDataTest >> testAMissingFileIsNilToSizeAndAnErrorToRead [
	"No file: sizeOf: answers nil, read:from:count: and truncate:to: signal, whether the directory is there or not."
	self in: 'missing' do: [
		self assert: (SystemData sizeOf: 'missing/none') isNil.
		self assert: (SystemData sizeOf: 'missing/no/such/file') isNil.
		self should: [ SystemData read: 'missing/none' from: 0 count: 1 ] raise: SystemDataError.
		self should: [ SystemData read: 'missing/no/none' from: 0 count: 1 ] raise: SystemDataError.
		self should: [ SystemData truncate: 'missing/none' to: 0 ] raise: SystemDataError ]
]

{ #category : #tests }
SystemDataTest >> testAListingNamesFilesAndDirectoriesSorted [
	"A directory's entries, each name with whether it is a directory, sorted bytewise (upper case first, then '-' and '.' before digits and letters); a missing directory has none; the data directory itself is listed as ''."
	self in: 'listing' do: [
		SystemData append: 'listing/b' bytes: #[] sync: false.
		SystemData append: 'listing/a.x' bytes: #[1] sync: false.
		SystemData append: 'listing/a-x' bytes: #[2] sync: false.
		SystemData append: 'listing/C' bytes: #[3] sync: false.
		SystemData append: 'listing/sub/inner' bytes: #[4] sync: false.
		self assert: (SystemData list: 'listing') equals: {
			'C' -> false. 'a-x' -> false. 'a.x' -> false. 'b' -> false. 'sub' -> true }.
		self assert: (SystemData list: 'listing/sub') equals: { 'inner' -> false }.
		self assert: (SystemData list: 'listing/none') isEmpty.
		self assert: ((SystemData list: '') includes: 'listing' -> true) ]
]

{ #category : #tests }
SystemDataTest >> testADeleteRemovesAFileAndAMissingOneIsNoError [
	"delete: answers true when it removed a file and false when none was there, in a directory that exists or not."
	self in: 'deleting' do: [
		SystemData append: 'deleting/f' bytes: #[1 2 3] sync: false.
		self assert: (SystemData delete: 'deleting/f').
		self assert: (SystemData sizeOf: 'deleting/f') isNil.
		self deny: (SystemData delete: 'deleting/f').
		self deny: (SystemData delete: 'deleting/no/such/f').
		self assert: (SystemData list: 'deleting') isEmpty ]
]

{ #category : #tests }
SystemDataTest >> testAReplaceIsWholeAndLeavesNoTemporaryFile [
	"replace:bytes: makes the file and its directory, then replaces it whole, shorter or longer; nothing but the file is left beside it: the temporary file was renamed over it."
	self in: 'replacing' do: [
		self assert: (SystemData replace: 'replacing/state/term' bytes: 'term 1') equals: 6.
		self assert: (SystemData replace: 'replacing/state/term' bytes: (self bytes: 't2')) equals: 2.
		self assert: (SystemData read: 'replacing/state/term' from: 0 count: 100) equals: (self bytes: 't2').
		self assert: (SystemData list: 'replacing/state') equals: { 'term' -> false }.
		self assert: (SystemData replace: 'replacing/state/term' bytes: #[]) equals: 0.
		self assert: (SystemData sizeOf: 'replacing/state/term') equals: 0.
		self assert: (SystemData list: 'replacing/state') equals: { 'term' -> false } ]
]

{ #category : #tests }
SystemDataTest >> testATruncateCutsATornTail [
	"A torn tail cut on open (TESSERA section 7.3): truncate:to: shortens the file and answers the size, its own size changes nothing, a size beyond the end signals, and an append continues at the new end."
	self in: 'truncating' do: [
		SystemData append: 'truncating/seg' bytes: 'record-1record-2torn' sync: true.
		self assert: (SystemData truncate: 'truncating/seg' to: 16) equals: 16.
		self assert: (SystemData read: 'truncating/seg' from: 0 count: 100) equals: (self bytes: 'record-1record-2').
		self assert: (SystemData truncate: 'truncating/seg' to: 16) equals: 16.
		self should: [ SystemData truncate: 'truncating/seg' to: 17 ] raise: SystemDataError.
		self assert: (SystemData sizeOf: 'truncating/seg') equals: 16.
		self assert: (SystemData append: 'truncating/seg' bytes: 'x' sync: false) equals: 17 ]
]

{ #category : #tests }
SystemDataTest >> testARefusedPathSignalsBeforeTheHostIsAsked [
	"A path that is absolute, goes up, has an empty name, '.' or '..', more than four names, a name longer than 128 bytes or another character, or is no String, signals SystemDataError for every operation; so do an offset, a count or a size that is no SmallInteger of at least 0, a count over 16 MiB, and bytes that are neither a ByteArray nor a String. Nothing is made."
	| refused |
	refused := { '../x'. '/abs'. 'a//b'. 'a/'. '.'. '..'. 'a/./b'. 'a/../b'. 'a/b/c/d/e'. 'with space'. 'a\b'. 'C:x'. (self nameOf: 129). nil. 42. #[97] }.
	refused do: [ :path |
		self should: [ SystemData sizeOf: path ] raise: SystemDataError.
		self should: [ SystemData read: path from: 0 count: 1 ] raise: SystemDataError.
		self should: [ SystemData append: path bytes: #[1] sync: false ] raise: SystemDataError.
		self should: [ SystemData replace: path bytes: #[1] ] raise: SystemDataError.
		self should: [ SystemData delete: path ] raise: SystemDataError.
		self should: [ SystemData truncate: path to: 0 ] raise: SystemDataError.
		self should: [ SystemData list: path ] raise: SystemDataError ].
	self should: [ SystemData sizeOf: '' ] raise: SystemDataError.
	self should: [ SystemData append: '' bytes: #[1] sync: false ] raise: SystemDataError.
	self should: [ SystemData read: 'refusing/f' from: -1 count: 1 ] raise: SystemDataError.
	self should: [ SystemData read: 'refusing/f' from: 0 count: -1 ] raise: SystemDataError.
	self should: [ SystemData read: 'refusing/f' from: 0 count: SystemData maxReadSize + 1 ] raise: SystemDataError.
	self should: [ SystemData read: 'refusing/f' from: nil count: 1 ] raise: SystemDataError.
	self should: [ SystemData truncate: 'refusing/f' to: -1 ] raise: SystemDataError.
	self should: [ SystemData append: 'refusing/f' bytes: 42 sync: false ] raise: SystemDataError.
	self should: [ SystemData replace: 'refusing/f' bytes: nil ] raise: SystemDataError.
	self assert: (SystemData list: 'refusing') isEmpty.
	self assert: (SystemData isValidPath: 'a/b/c/d').
	self assert: (SystemData isValidPath: (self nameOf: 128)).
	self assert: (SystemData isValidPath: '.term.replacing-1-0')
]
