"TesseraFileStoreTest's cases again over real files (TESSERA §2.1, §7.3): the store's disk is a TesseraScratchDisk, a directory of its own in the scratch data directory manytalk test grants each run (hood item H5), so that every append is synced, every replace goes through a temporary file and a rename, and every truncate is real. Where no data directory is granted (an MCP image, manytalk run without --data-dir) the cases are skipped. A power loss cannot be injected into real files: that case is the memory disk's alone."
Class {
	#name : #TesseraFileStoreOnFilesTest,
	#superclass : #TesseraFileStoreTest,
	#category : 'Tessera-Store-Tests'
}

{ #category : #running }
TesseraFileStoreOnFilesTest >> setUp [
	SystemData isGranted ifFalse: [ ^ self skip: 'no data directory: manytalk test grants a scratch one' ].
	disk := TesseraScratchDisk fresh
]

{ #category : #tests }
TesseraFileStoreOnFilesTest >> testAPowerLossKeepsWhatWasSynced [
	"A power loss cannot be injected into real files."
	^ self skip: 'a power loss cannot be injected into real files'
]
