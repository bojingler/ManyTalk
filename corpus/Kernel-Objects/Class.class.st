"I am the class of every instance-side class object. A class is a global, named behavior with a
metaclass as its class. Its name is bound in Smalltalk (the SystemDictionary) through the
synchronised binding-modification protocol (§1.10): rebinding a name does not alter existing
instances, descriptors or hashes. Its class-side state is constants (ADR-014, spec §4.9): the
class variables and class-side instance variables are bound by the class-side initialize and
sealed afterwards — in the boot phase for the classes of the corpus, by the definition for a
class defined at run time — unless the class header declares them var ('var Armed'), in which
case they stay shared cells that accept shareable values (ADR-011 E.3)."
Class {
	#name : #Class,
	#superclass : #ClassDescription,
	#category : 'Kernel-Objects'
}

{ #category : #accessing }
Class >> instanceSide [
	^ self
]

{ #category : #accessing }
Class >> classVariableNames [
	"The names of the class variables declared in the class header, as an Array of Strings."
	<primitive: #classVariableNames>
	self primitiveFailed
]

{ #category : #testing }
Class >> isMeta [
	^ false
]

{ #category : #initialization }
Class >> initialize [
	"Classes are initialised in the boot phase: Smalltalk bootstrapClasses runs every class-side
	initialize, the one place that binds class variables and class-side instance variables, and
	bootstrapSeal seals them afterwards (ADR-009, ADR-014). No lazy initialisation: a store after
	sealing fails unless the variable is declared var."
	^ self
]

{ #category : #private }
Class >> privateSealClassSide [
	"Seal my class side (ADR-014 §1; spec §4.9): my class variables and class-side instance
	variables not declared var become constants. Privileged: run by Smalltalk bootstrapSeal in
	the boot process; it fails anywhere else."
	<primitive: #bindingsSeal>
	^ self error: 'class-side state is sealed by the boot phase and code modification only (ADR-014)'
]
