"The host's file system through the fileRead and fileWrite primitives (PRIMITIVES.md): read: answers the whole contents of one file as a ByteArray; write:contents: replaces one whole file with the bytes of a String or ByteArray and answers how many it wrote. Reading a file is an external input, writing one an external effect (section 30.1), refused inside a transaction before effect (section 16.6). Which files an image may read or write is the host's decision, not the image's: manytalk serve --assets-dir grants reads of the files of that directory, manytalk serve --sources-dir (ADR-021 D.6) writes — and reads back — of exactly the Tonel files of its package directories (<Package>/<Class>.class.st, <Package>/<Class>.extension.st, <Package>/package.st; the paths canonicalised and kept inside it), every other command refuses every read and write, and a refused or failed operation is an Error (SECURITY.md). Its consumers are HttpServer, serving the browser tool assets from disk during development, and SourcesWriter (Web-Tools), rewriting the Tonel files after the browser's edits."
Class {
	#name : #SystemFile,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #primitives }
SystemFile class >> read: aPathString [
	"The bytes of the file at aPathString, as the host resolves it; an Error when the host refuses the path or cannot read the file."
	<primitive: #fileRead>
	^ self error: 'cannot read the file ', aPathString
]

{ #category : #primitives }
SystemFile class >> write: aPathString contents: aStringOrByteArray [
	"Replace the whole file at aPathString, as the host resolves it, with the bytes of aStringOrByteArray (a String's UTF-8 bytes) and answer how many were written; the old file stays whole until the new one is in place. An Error when the host refuses the path or cannot write the file; inside a transaction, TransactionEffectError before effect (an external effect)."
	<primitive: #fileWrite>
	^ self error: 'cannot write the file ', aPathString
]
