"Fixture of PackageManagerTest (ADR-021 C.2, D.2; §28.3, §1.10): a value class with one field, on
which the test asks the manager to install a protected semantic operation (=, hash) — refused by
the install primitive before effect with ProtectedSemanticsError, which the manager answers as the
refusal refused — and an ordinary method, which is installed. Built with label:."
Class {
	#name : #PackageManagerValueFixture,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #label ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
PackageManagerValueFixture class >> label: aSymbol [
	^ self basicNew setLabel: aSymbol; complete
]

{ #category : #initialization }
PackageManagerValueFixture >> setLabel: aSymbol [
	label := aSymbol
]

{ #category : #accessing }
PackageManagerValueFixture >> label [
	^ label
]
