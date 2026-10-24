"Fixture of CodeGeneratorTest (ADR-021 B.1, B.4; slice WS-B6.2): the superclass of
CodeGeneratorFixture, declaring the class variable Default that its subclass's golden method
registry assigns — the role ValueObject's Default plays in mt-compiler's golden harness, a class
variable declared by a superclass. var, because a method assigns it outside a class-side
initialize (ADR-014 §6). Never instantiated; its methods are never sent."
Class {
	#name : #CodeGeneratorFixtureBase,
	#superclass : #IdentityObject,
	#classVars : [ 'var Default' ],
	#category : 'Kernel-Compiler-Tests'
}
