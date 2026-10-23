"The host's file system through the fileRead primitive (PRIMITIVES.md): read: answers the whole contents of one file as a ByteArray. Reading a file is an external input (section 30.1). Which files an image may read is the host's decision, not the image's: manytalk serve --assets-dir grants the files of that directory and nothing else, every other command refuses every read, and a refused or failed read is an Error (SECURITY.md). Its only consumer is HttpServer, serving the browser tool assets from disk during development."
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
