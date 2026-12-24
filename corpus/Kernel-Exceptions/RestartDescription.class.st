"I describe one restart that the signal of an exception sees (spec §5.5.3): what Exception >>
restarts answers for each. I carry the name to choose it by, the text that says what it does
(nil when none was given), the number of arguments its block takes, whether it is the signal's
own, #resume (isStandard), and whether choosing it at the signal point would abandon a transaction
(abandonsTransaction, §18.5). parameters is the declaration of a restart that can be offered to
another process (§19.12.2), nil for a local one; isOfferable tells the two apart. withRestart:do:
establishes local restarts, withRestart:offering:do: those that can be offered.

I am a value and only describe: I name neither the restart's block nor its activation, and
nobody can invoke anything through me. Exception >> invokeRestart:with: does that, in a handler."
Class {
	#name : #RestartDescription,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #name, #reportText, #parameterCount, #parameters, #isStandard, #abandonsTransaction ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
RestartDescription class >> standard [
	"The restart of a resumable signal itself: it takes the value the signal is resumed with."
	^ self basicNew
		setName: #resume
			reportText: nil
			parameterCount: 1
			parameters: nil
			isStandard: true
			abandonsTransaction: false;
		complete
]

{ #category : #'instance creation' }
RestartDescription class >> standardTaking: aDeclaration [
	"The standard restart as an offer lists it, with the kind of the resumption value (§19.12.2)."
	^ self basicNew
		setName: #resume
			reportText: nil
			parameterCount: 1
			parameters: aDeclaration
			isStandard: true
			abandonsTransaction: false;
		complete
]

{ #category : #'instance creation' }
RestartDescription class >> name: aSymbol reportText: aText parameterCount: anInteger parameters: aDeclaration abandonsTransaction: aBoolean [
	^ self basicNew
		setName: aSymbol
			reportText: aText
			parameterCount: anInteger
			parameters: aDeclaration
			isStandard: false
			abandonsTransaction: aBoolean;
		complete
]

{ #category : #initialization }
RestartDescription >> setName: aSymbol reportText: aText parameterCount: anInteger parameters: aDeclaration isStandard: standard abandonsTransaction: abandons [
	name := aSymbol.
	reportText := aText.
	parameterCount := anInteger.
	parameters := aDeclaration.
	isStandard := standard.
	abandonsTransaction := abandons
]

{ #category : #accessing }
RestartDescription >> name [
	^ name
]

{ #category : #accessing }
RestartDescription >> reportText [
	"The text given with withRestart:report:do:, or nil."
	^ reportText
]

{ #category : #accessing }
RestartDescription >> parameterCount [
	^ parameterCount
]

{ #category : #accessing }
RestartDescription >> parameters [
	"What an offerable restart declares of the arguments of its block, in their order, or nil: an
	array literal of pairs, each a name and a kind, as #(#(replacement completedValue)). A kind made
	of others is an array literal too: #(optional scalar), #(boundedSequence scalar 10). The kinds
	are those of BlockClosure >> withRestart:offering:do:."
	^ parameters
]

{ #category : #testing }
RestartDescription >> isOfferable [
	"Whether the restart may be offered beyond its process."
	^ parameters notNil
]

{ #category : #testing }
RestartDescription >> isStandard [
	"Whether I describe the signal's own restart, which resumes it, and not one that a
	withRestart:do: named #resume."
	^ isStandard
]

{ #category : #testing }
RestartDescription >> abandonsTransaction [
	"Whether the restart lies outside a transaction that contains the signal point (§18.5)."
	^ abandonsTransaction
]

{ #category : #printing }
RestartDescription >> printOn: aStream [
	aStream nextPutAll: 'a RestartDescription('; print: name; nextPut: $)
]
