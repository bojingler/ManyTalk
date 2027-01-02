"Example 7 of spec §33.6: a value-version workflow that constructs replacements without changing
existing values (§28.6).

A value's descriptor (fields, equality key, domain, constraints) is protected: it cannot be edited
in place (§28.6.1), and no value ever changes after completion. Evolving a value type therefore
means establishing a *new version*, a fresh concrete class with its own descriptor and its own
nominal equality domain (§28.6.2), and letting the application construct replacements for the
values it wants to carry over (§28.6.3). The workflow has five steps:

1. establish and validate the new descriptor;
2. establish the new concrete value class (steps 1 and 2 are one privileged operation, here
   ValueClass named:fields:equalityKey:; the class header of a Tonel file is the declarative form
   of the same operation);
3. install its permitted ordinary behaviour (the new class inherits the ValueObject protocol:
   fromFields:, descriptor reflection, = and hash; methods of its own go through the ordinary
   code-modification protocol of §28.3, which the browser tools expose);
4. optionally rebind selected source-level names, so that code compiled afterwards means the new
   version (Smalltalk at:put:, code modification: the binding is sealed, ADR-014 §3);
5. leave existing values associated with their original descriptors.

Migration is ordinary application computation: it reads old values through their accessors,
completes new values through the new descriptor (whose constraints are validated), and installs
them with ordinary stores (§28.6.4) that obey ownership, shared storage, actors and transactions
like any other store. The identity object receiving a replacement stays the same object
(§28.6.5). The runtime never treats an old value and its replacement as interchangeable: they are
in different nominal domains and compare unequal (§28.6.5), and the old descriptor remains
available for reflection and reconstruction while anything refers to it (§28.6.6).

The example migrates a money value from ExampleMoney (amount, currency) to a version with a
scale field, inside an account record, and shows at each step what did not change. See
docs/understand/programming-model/07-value-versions.md for the narrative."
Class {
	#name : #Example07ValueVersions,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example07ValueVersions >> testValueVersionWorkflow [
	<conforms: 'E-33.6-07'>
	| version1 old oldHash oldDescriptor account identityHashBefore version2 replacement |
	version1 := ExampleMoney.
	old := ExampleMoney amount: 100 currency: 'CHF'.
	oldHash := old hash.
	oldDescriptor := old class valueDescriptor.
	account := ExampleAccount holder: 'ada' balance: old.
	identityHashBefore := account identityHash.
	"Nothing edits an established descriptor or a completed value in place (§28.6.1, §1.10):
	the attempts fail before any effect."
	self should: [ oldDescriptor instVarAt: 2 put: #(amount currency scale) ] raise: ProtectedObjectError.
	self should: [ old instVarAt: 1 put: 200 ] raise: ImmutableError.
	self assert: old amount = 100.
	"Steps 1 and 2: a new version is a fresh concrete class with its own descriptor and domain;
	it is answered, not bound, and the first version is untouched (§28.6.2)."
	version2 := ValueClass named: #ExampleMoney fields: #(amount currency scale) equalityKey: #(amount currency scale).
	self deny: version2 == version1.
	self deny: version2 valueDescriptor == oldDescriptor.
	self deny: version2 valueDescriptor domain == oldDescriptor domain.
	self assert: version2 valueDescriptor fieldNames = #(amount currency scale) asArray.
	self assert: version1 valueDescriptor == oldDescriptor.
	self assert: (Smalltalk at: #ExampleMoney) == version1.
	"Step 3: the inherited value protocol is all this version needs here. Constructing a
	replacement reads the old value through its accessors and completes the new one through
	the new descriptor (§28.6.3); the old value is not consulted again afterwards."
	replacement := version2 fromFields: { old amount. old currency. 2 }.
	self assert: replacement class == version2.
	self assert: (replacement instVarAt: 3) = 2.
	"Installing the replacement is an ordinary store into the account record: the record keeps
	its identity, its identity hash and its other fields (§28.6.4, §28.6.5)."
	account balance: replacement.
	self assert: account identityHash = identityHashBefore.
	self assert: account holder = 'ada'.
	self assert: account balance == replacement.
	"Step 5: the old value keeps its class, descriptor, representation and semantic hash
	(§28.6.2, §28.6.3), and it is not interchangeable with the replacement (§28.6.5)."
	self assert: old class == version1.
	self assert: old class valueDescriptor == oldDescriptor.
	self assert: old amount = 100.
	self assert: old hash = oldHash.
	self assert: old = (version1 amount: 100 currency: 'CHF').
	self deny: old = replacement.
	self deny: replacement = old.
	"Step 4, optional: rebinding the name makes code compiled from now on mean the new version;
	existing values and code holding the old class are unaffected (§28.6.2, §28.6.6). The
	example restores the binding so that later examples see the declared version."
	[ Smalltalk at: #ExampleMoney put: version2.
	  self assert: (Smalltalk at: #ExampleMoney) == version2.
	  self assert: old class == version1.
	  self assert: old class valueDescriptor == oldDescriptor.
	  self assert: (version1 amount: 100 currency: 'CHF') = old.
	  self assert: (version1 fromFields: #(100 'CHF')) hash = oldHash ]
		ensure: [ Smalltalk at: #ExampleMoney put: version1 ].
	self assert: (Smalltalk at: #ExampleMoney) == version1.
	"Migration validates like any construction: a replacement violating the new descriptor's
	completion rules fails without effect on the record (§28.6.3)."
	self should: [ account balance: (version2 fromFields: #(1 'CHF')) ] raise: ValueConstructionError.
	self assert: account balance == replacement
]
