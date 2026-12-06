"Fixture of TransactionReadObjectsTest (ADR-T01 F row H14; slice tessera-hood-readset): an
identity object of 64-bit words, which basicAt: reads as owned word storage, so that a recording
transaction lists it; the kernel's only word class, Float, makes values, which are never listed."
Class {
	#name : #TransactionReadObjectsWords,
	#superclass : #IdentityObject,
	#type : #variableWord,
	#category : 'Kernel-Tests'
}
