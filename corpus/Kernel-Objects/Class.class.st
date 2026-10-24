"I am the class of every instance-side class object. A class is a global, named behavior with a
metaclass as its class. Its name is bound in Smalltalk (the SystemDictionary) through the
synchronised binding-modification protocol (§1.10): rebinding a name does not alter existing
instances, descriptors or hashes. Its class-side state is constants (ADR-014, spec §4.9): the
class variables and class-side instance variables are bound by the class-side initialize and
sealed afterwards — in the boot phase for the classes of the corpus, by the definition for a
class defined at run time — unless the class header declares them var ('var Armed'), in which
case they stay shared cells that accept shareable values (ADR-011 E.3). Each read and each store
of a var variable is one shared access (spec §4.9.1, §3.3–3.4): linearizable outside a
transaction, part of the transaction's coherent view inside one — a class variable's binding
carries its own version word, a class-side instance variable's slot one of the session's stripes
(ADR-019 D.1, D.2). A compound update — a read and a store, or several variables kept consistent
with each other — is atomic only inside a transaction, which publishes its writes together or
none and retries when another writer intervened: 'Transaction atomic: [Hits := Hits + 1]'.
classSideDeclarations answers the forms the header gives the class-side variables (var, and the
local, dynamic and once of ADR-021 F.1), the record the in-image compiler and the browser read."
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

{ #category : #accessing }
Class >> classSideDeclarations [
	"The forms the class header gives its class-side variables (ADR-014 §2; ADR-021 F.1): one
	fresh { name. form } Array per class variable or class-side instance variable the class
	declares with a form — the name a Symbol, the form #var, #local, #dynamic or #once —, in
	header order, the class variables first; a constant has no entry, so the Array is empty for a
	class whose class-side variables are all constants. The metaclass's declarations record read
	back (runtime layout version 8): what the in-image compiler desugars (ScopeAnalyser) and what
	the browser's header shows (slice WS-B6.3)."
	<primitive: #classSideDeclarations>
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
