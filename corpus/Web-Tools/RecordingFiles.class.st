"A stand-in for SystemFile in the SourcesWriter tests (slice WS-E8.4): files kept in memory, path -> bytes, answering read: (a ByteArray, or an Error for a missing file) and write:contents: (the bytes of a String or ByteArray, or an Error for a path refused with refuse:), and recording every write in order. No file system, no host primitive: the tests drive the writer's editing exactly as manytalk serve --sources-dir drives it over the granted directory.

Since slice WS-MV5 (ADR-035 K.7, K.8) I stand in for the host's bases too, once a test takes them (takeBases, as the host reads every file at the grant): a write over a file that differs from its base is refused with the host's conflict, diverged: answers the files that differ with both texts as the host's sourcesDiverged does — the hash my own token of the bytes, not a SHA-256 —, rebase:hash: makes a file its base again, and readOnly: names a writing process, which refuses every write. Since slice WS-MV10 takeOver: stands in for K.7's take-over — no writer named any more, except that while the take-over's change journal waits for the image the writer before stays named and the answer says takingOver, until journalStarted — and setAside: for where the take-over set aside the session a killed writer left. Without bases diverged: and readOnly fail, as the host refuses them where no sources root is granted."
Class {
	#name : #RecordingFiles,
	#superclass : #IdentityObject,
	#instVars : [ 'foreign', 'passedOver', 'contents', 'writes', 'refused', 'bases', 'writer', 'textFiles', 'adoptions', 'takingOver', 'setAside', 'pathsAtOnce', 'unanswered', 'afterWrite', 'reads', 'ignoringCapitals', 'problems' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
RecordingFiles class >> new [
	^ self basicNew initialize
]

{ #category : #initialization }
RecordingFiles >> initialize [
	contents := Dictionary new.
	writes := OrderedCollection new.
	refused := Set new.
	reads := OrderedCollection new.
	ignoringCapitals := false
]

{ #category : #files }
RecordingFiles >> at: aPath put: aString [
	"Put a file in place, as if it were on disk before the writer ran."
	contents at: aPath put: aString utf8Encoded
]

{ #category : #files }
RecordingFiles >> textAt: aPath [
	"The file's text, or nil when there is no such file."
	^ (contents at: aPath ifAbsent: [ ^ nil ]) utf8Decoded
]

{ #category : #files }
RecordingFiles >> paths [
	"The files there are, in order."
	^ contents keys asArray sorted
]

{ #category : #files }
RecordingFiles >> refuse: aPath [
	"Refuse every later write of aPath, as the host refuses a path outside its rules."
	refused add: aPath
]

{ #category : #files }
RecordingFiles >> afterEachWrite: aBlockOrNil [
	"Evaluate aBlockOrNil once a file is written: what it finds then is what a process would leave that ended there."
	afterWrite := aBlockOrNil
]

{ #category : #files }
RecordingFiles >> accept: aPath [
	"Take writes of aPath again (refuse:)."
	refused remove: aPath ifAbsent: [ nil ]
]

{ #category : #files }
RecordingFiles >> read: aPath [
	"The file's bytes, as SystemFile read: answers them; an Error for a missing file."
	reads add: aPath.
	(self isHidden: aPath) ifTrue: [ ^ self error: 'cannot read the file ', aPath ].
	^ contents at: (self placeOf: aPath) ifAbsent: [ self error: 'cannot read the file ', aPath ]
]

{ #category : #files }
RecordingFiles >> reads [
	"The paths read, in order."
	^ reads asArray
]

{ #category : #files }
RecordingFiles >> ignoreCapitals [
	"Be a disk that doesn't tell capitals apart, as a Mac's and Windows' are: a file is there under every spelling of its path, and keeps the one it was made with."
	ignoringCapitals := true
]

{ #category : #files }
RecordingFiles >> placeOf: aPath [
	"The path under which the file aPath names is kept: a folder's is the one that it was made with, too."
	| folder |
	(ignoringCapitals not or: [ contents includesKey: aPath ]) ifTrue: [ ^ aPath ].
	contents keysDo: [ :each | (each sameAs: aPath) ifTrue: [ ^ each ] ].
	folder := [ :path | path copyFrom: 1 to: path size - (path reversed indexOf: $/) + 1 ].
	contents keysDo: [ :each | ((folder value: each) sameAs: (folder value: aPath)) ifTrue: [ ^ (folder value: each), (aPath copyFrom: (folder value: aPath) size + 1 to: aPath size) ] ].
	^ aPath
]

{ #category : #bases }
RecordingFiles >> hashOf: aRelativePath [
	"The token of the file's bytes as they are now."
	^ self tokenOf: (contents at: (self absolutePathOf: aRelativePath) ifAbsent: [ nil ])
]

{ #category : #files }
RecordingFiles >> write: aPath contents: aStringOrByteArray [
	"Replace the file with the bytes of aStringOrByteArray and answer their count, as SystemFile write:contents: does; an Error for a refused path. With bases (takeBases) the host's compare first: a file that differs from its base is refused with a conflict, and every write while readOnly: names a writer."
	| bytes |
	((refused includes: aPath) or: [ (self placeOf: aPath) ~= aPath and: [ (self placeOf: aPath) endsWith: (aPath copyFrom: aPath size - (aPath reversed indexOf: $/) + 1 to: aPath size) ] ]) ifTrue: [ ^ self error: 'cannot write the file ', aPath ].
	(self isHidden: aPath) ifTrue: [ ^ self error: 'cannot write the file ', aPath ].
	bytes := aStringOrByteArray asByteArray.
	bases isNil ifFalse: [
		writer isNil ifFalse: [ ^ self error: 'readOnly: this process reads the project only — ', writer, ' — and writes no file' ].
		(contents at: aPath ifAbsent: [ nil ]) = (bases at: aPath ifAbsent: [ nil ]) ifFalse: [
			^ self error: 'conflict: ', aPath, ' changed on disk since the image read or wrote it' ].
		bases at: aPath put: bytes ].
	contents at: aPath put: bytes.
	writes add: aPath.
	afterWrite isNil ifFalse: [ afterWrite value ].
	^ bytes size
]

{ #category : #bases }
RecordingFiles >> takeBases [
	"Every file as it is now is its base, as the host reads the sources root at the grant (slice WS-MV5)."
	bases := Dictionary new.
	contents keysAndValuesDo: [ :path :bytes | (self isPassedOver: path) ifFalse: [ bases at: path put: bytes ] ]
]

{ #category : #bases }
RecordingFiles >> passOver: aFolderPath [
	"As the host does with every folder, for aFolderPath, '/sources/Lost/': while it has no package.st its files have no base, and differ for no poll. The tests' other folders may do without one."
	passedOver := (passedOver ifNil: [ #() ]), { aFolderPath }
]

{ #category : #bases }
RecordingFiles >> removeWhatLay [
	"Somebody deletes what lay in the folders passed over (passOver:) and was never taken in."
	passedOver isNil ifTrue: [ ^ self ].
	(self paths select: [ :path | (passedOver anySatisfy: [ :each | path beginsWith: each ]) and: [ (bases includesKey: path) not ] ]) do: [ :path | self remove: path ]
]

{ #category : #bases }
RecordingFiles >> isPassedOver: aPath [
	^ passedOver notNil and: [ passedOver anySatisfy: [ :each | (aPath beginsWith: each) and: [ (contents includesKey: each, 'package.st') not ] ] ]
]

{ #category : #bases }
RecordingFiles >> unreadAmong: somePathsOrNil [
	"As the host's answer: the files without a base in the folders that somePathsOrNil give with the file *, or in all with */*."
	(somePathsOrNil isNil or: [ passedOver isNil ]) ifTrue: [ ^ #() ].
	^ ((self paths select: [ :path | (self isPassedOver: path) and: [ somePathsOrNil anySatisfy: [ :each | each = '*/*' or: [ (each endsWith: '/*') and: [ (self relativePathOf: path) beginsWith: (each copyFrom: 1 to: each size - 1) ] ] ] ] ])
		collect: [ :path | self relativePathOf: path ]) asArray
]

{ #category : #bases }
RecordingFiles >> remove: aPath [
	"Remove a file, as a hand edit or a checkout may."
	contents removeKey: aPath ifAbsent: [ nil ]
]

{ #category : #bases }
RecordingFiles >> readOnly: aWriterString [
	"Serve read-only from now on, aWriterString the process that writes (ADR-035 K6 (b))."
	writer := aWriterString
]

{ #category : #bases }
RecordingFiles >> takeOver: aBoolean [
	"Write from now on (ADR-035 K.7's take-over; slice WS-MV10): no writer named — with aBoolean once the image started the take-over's change journal (journalStarted): until then the writer before stays named and diverged:texts: says takingOver, as the host does."
	takingOver := aBoolean.
	aBoolean ifFalse: [ writer := nil ]
]

{ #category : #bases }
RecordingFiles >> journalStarted [
	"The image started the take-over's change journal, as the host learns when the image reads the journal's start record (slice WS-MV10): the floor opens."
	takingOver == true ifTrue: [
		takingOver := false.
		writer := nil ]
]

{ #category : #bases }
RecordingFiles >> setAside: aPathOrNil [
	"Where the take-over set aside the session the writer before left without its stop, which diverged:texts: answers (setAside; slice WS-MV10)."
	setAside := aPathOrNil
]

{ #category : #bases }
RecordingFiles >> readOnly [
	"The writing process when I serve read-only, else nil; an Error without bases, as the host refuses where no sources root is granted."
	bases isNil ifTrue: [ ^ self error: 'no sources root is granted' ].
	^ writer
]

{ #category : #bases }
RecordingFiles >> tokenOf: aByteArrayOrNil [
	"My hash of a file's bytes — their String's hash, printed —, nil for no file: what the writer compares and hands back, never a SHA-256."
	aByteArrayOrNil isNil ifTrue: [ ^ nil ].
	^ 'h', aByteArrayOrNil asString hash printString, '-', aByteArrayOrNil size printString
]

{ #category : #bases }
RecordingFiles >> relativePathOf: aPath [
	"A test's absolute path made relative to the writer's directory (its first two parts: '/sources/')."
	| rest |
	rest := aPath copyFrom: 2 to: aPath size.
	^ rest copyFrom: (rest indexOf: $/) + 1 to: rest size
]

{ #category : #bases }
RecordingFiles >> absolutePathOf: aRelativePath [
	"The test's path of a file relative to the writer's directory: the directory is /sources."
	^ '/sources/', aRelativePath
]

{ #category : #bases }
RecordingFiles >> textFiles: anInteger [
	"Hand over the texts of at most anInteger files a call, as the host bounds a poll (the others deferred)."
	textFiles := anInteger
]

{ #category : #bases }
RecordingFiles >> pathsAtOnce [
	"How many paths a poll may name (pathsAtOnce:), as SystemSources says it for the host."
	^ pathsAtOnce ifNil: [ SystemSources pathsAtOnce ]
]

{ #category : #bases }
RecordingFiles >> pathsAtOnce: anInteger [
	"Refuse a poll that names more than anInteger paths, as the host refuses a list beyond its bound."
	pathsAtOnce := anInteger
]

{ #category : #bases }
RecordingFiles >> refusePollOf: aRelativePathOrNil texts: aBoolean [
	"Refuse, until I am told another, every poll with or without texts that names aRelativePathOrNil."
	unanswered := { aRelativePathOrNil. aBoolean }
]

{ #category : #bases }
RecordingFiles >> diverged: somePathsOrNil texts: aBoolean [
	"As the host's sourcesDiverged (SystemSources diverged:texts:): JSON text of the files that differ from their bases — every one, or those somePathsOrNil names, relative to the writer's directory —, each with its hash and its base's and, with aBoolean, both texts for at most textFiles files (the others deferred); an Error without bases."
	| candidates files var handed |
	bases isNil ifTrue: [ ^ self error: 'no sources root is granted' ].
	somePathsOrNil isNil ifFalse: [
		somePathsOrNil size > self pathsAtOnce ifTrue: [ ^ self error: 'too many paths' ].
		(unanswered notNil and: [ (unanswered at: 2) = aBoolean and: [ somePathsOrNil includes: (unanswered at: 1) ] ])
			ifTrue: [ ^ self error: 'no answer' ] ].
	candidates := Set new.
	somePathsOrNil isNil
		ifTrue: [
			contents keysDo: [ :path | candidates add: (self relativePathOf: path) ].
			bases keysDo: [ :path | candidates add: (self relativePathOf: path) ] ]
		ifFalse: [ somePathsOrNil do: [ :each | ((each beginsWith: '*/') or: [ each endsWith: '/*' ]) ifFalse: [ candidates add: each ] ] ].
	files := OrderedCollection new.
	handed := 0.
	(candidates asArray sorted: [ :a :b | a <= b ]) do: [ :rel | | now base |
		now := contents at: (self absolutePathOf: rel) ifAbsent: [ nil ].
		base := bases at: (self absolutePathOf: rel) ifAbsent: [ nil ].
		(now = base or: [ base isNil and: [ self isPassedOver: (self absolutePathOf: rel) ] ]) ifFalse: [ | file |
			file := Dictionary new
				at: 'path' put: rel;
				at: 'hash' put: (self tokenOf: now);
				at: 'baseHash' put: (self tokenOf: base);
				yourself.
			aBoolean == true ifTrue: [
				(textFiles notNil and: [ handed >= textFiles ])
					ifTrue: [ file at: 'deferred' put: true ]
					ifFalse: [
						handed := handed + 1.
						file
							at: 'base' put: (base ifNotNil: [ :bytes | bytes utf8Decoded ]);
							at: 'disk' put: (now ifNotNil: [ :bytes | bytes utf8Decoded ]).
						(problems notNil and: [ now notNil and: [ problems includesKey: rel ] ]) ifTrue: [ file at: 'problem' put: (problems at: rel) ] ] ].
			files add: file ] ].
	^ Json render: (Dictionary new at: 'readOnly' put: writer; at: 'takingOver' put: takingOver == true; at: 'setAside' put: setAside; at: 'files' put: files asArray; at: 'there' put: (self thereAmong: somePathsOrNil); at: 'foreign' put: (self foreignAmong: somePathsOrNil); at: 'unread' put: (self unreadAmong: somePathsOrNil); at: 'more' put: 0; yourself)
]

{ #category : #files }
RecordingFiles >> hide: aFolderPath [
	"The folder aFolderPath, '/sources/Linked/', is one that a build reads and the image can't, a link or one with a name that the tools don't write."
	foreign := (foreign ifNil: [ #() ]), { aFolderPath }
]

{ #category : #files }
RecordingFiles >> isHidden: aPath [
	^ foreign notNil and: [ foreign anySatisfy: [ :each | aPath beginsWith: each ] ]
]

{ #category : #bases }
RecordingFiles >> foreignAmong: somePathsOrNil [
	"As the host's answer: the hidden files of the names that somePathsOrNil give with the folder *."
	| names |
	names := ((somePathsOrNil ifNil: [ #() ]) select: [ :each | each beginsWith: '*/' ]) collect: [ :each | each copyFrom: 2 to: each size ].
	foreign isNil ifTrue: [ ^ #() ].
	^ ((self paths select: [ :path | (self isHidden: path) and: [ names anySatisfy: [ :name | path endsWith: name ] ] ])
		collect: [ :path | Dictionary new at: 'path' put: (self relativePathOf: path); at: 'text' put: (self textAt: path); yourself ]) asArray
]

{ #category : #bases }
RecordingFiles >> thereAmong: somePathsOrNil [
	"As the host's answer: the bases' files of the names that somePathsOrNil give with the folder *, in whatever folder, and whatever their capitals; and those in the folders that they give with the file *."
	| names folders |
	folders := ((somePathsOrNil ifNil: [ #() ]) select: [ :each | each endsWith: '/*' ]) collect: [ :each | each copyFrom: 1 to: each size - 1 ].
	names := (((somePathsOrNil ifNil: [ #() ]) select: [ :each | each beginsWith: '*/' ]) collect: [ :each | (each copyFrom: 3 to: each size) asLowercase ]) asSet.
	(folders isEmpty and: [ names isEmpty ]) ifTrue: [ ^ #() ].
	^ ((bases keys asArray collect: [ :each | self relativePathOf: each ]) select: [ :each |
		(folders anySatisfy: [ :folder | each beginsWith: folder ]) or: [ names includes: (each copyFrom: (each indexOf: $/) + 1 to: each size) asLowercase ] ]) asArray sorted
]

{ #category : #bases }
RecordingFiles >> refuseIn: aRelativePath saying: aStringOrNil [
	"From now on a build refuses the file, in these words, as the host's reader would; nil for no longer."
	problems isNil ifTrue: [ problems := Dictionary new ].
	aStringOrNil isNil ifTrue: [ problems removeKey: aRelativePath ifAbsent: [ nil ] ] ifFalse: [ problems at: aRelativePath put: aStringOrNil ]
]

{ #category : #bases }
RecordingFiles >> adopt: aRelativePath hash: aHash [
	"As the host's sourcesRebase of a file taken in (no journal here): rebase:hash:, the path recorded (adoptions)."
	adoptions isNil ifTrue: [ adoptions := OrderedCollection new ].
	adoptions add: aRelativePath.
	^ self rebase: aRelativePath hash: aHash
]

{ #category : #bases }
RecordingFiles >> adoptions [
	"The paths taken in as a session's adoption (adopt:hash:), in order: what the host would make the change journal's expectation too."
	^ adoptions ifNil: [ #() ] ifNotNil: [ :all | all asArray ]
]

{ #category : #bases }
RecordingFiles >> rebase: aRelativePath hash: aHash [
	"As the host's sourcesRebase: the file's bytes now are its base when they are those of aHash ('absent' for none) — true —, else false."
	| path now |
	path := self absolutePathOf: aRelativePath.
	now := contents at: path ifAbsent: [ nil ].
	(now isNil ifTrue: [ aHash = 'absent' ] ifFalse: [ (self tokenOf: now) = aHash ]) ifFalse: [ ^ false ].
	now isNil ifTrue: [ bases removeKey: path ifAbsent: [ nil ] ] ifFalse: [ bases at: path put: now ].
	^ true
]

{ #category : #accessing }
RecordingFiles >> writes [
	"The paths written, in order."
	^ writes asArray
]
