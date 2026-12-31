"Example 55 of spec §33.6: a process-local binding whose initialization rule performs an external
effect, first read outside a transaction, beside the same binding first read inside one (§6.4).

	generator := ProcessLocal fresh: [ Random new ].
	generator value

The rule of a process-local binding is ordinary code of the process that reads the binding first,
run at the read. Random new asks the operating system for entropy, which is an external effect.

- Read outside a transaction, the rule runs and the binding holds the generator.
- Read inside one, the rule runs there and may do what a transaction may do. Asking for entropy is
  not among that: TransactionEffectError is signalled inside the rule, before the effect, the rule
  does not complete, and the binding is still uninitialized. A later read runs the rule again, and
  outside the transaction it succeeds.

Whether a program works must not depend on where the first read happens to be. Either read such a
binding once before the transaction, or give it a rule without an external effect. (The rule of a
write-once binding is restricted wherever it is read, §4.9.5, so there the mistake shows at once.)
See docs/understand/programming-model/55-rule-with-an-effect.md."
Class {
	#name : #Example55RuleWithAnEffect,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example55RuleWithAnEffect >> testTheFirstReadOutsideAndInsideATransaction [
	<conforms: 'E-33.6-55'>
	| newBinding noted outside inside refusal generator |
	"The rule notes what its effect does: #seeded, or the class of the error signalled in it."
	noted := SharedStorage size: 1 initial: nil.
	newBinding := [ ProcessLocal fresh: [ | seeded |
		seeded := [ Random new ] on: TransactionEffectError do: [ :refused |
			noted at: 1 put: refused class name.
			refused pass ].
		noted at: 1 put: #seeded.
		seeded ] ].
	"First read outside a transaction: the binding is initialized, and keeps its value."
	outside := newBinding value.
	self deny: outside isBound.
	generator := outside value.
	self assert: #seeded equals: (noted at: 1).
	self assert: outside isBound.
	self assert: outside value == generator.
	self assert: (Transaction atomic: [ outside value == generator ]).
	"First read inside one: refused inside the rule, and the binding stays uninitialized."
	inside := newBinding value.
	noted at: 1 put: nil.
	refusal := Transaction atomic: [ | refused |
		refused := [ inside value. #initialized ] on: TransactionEffectError do: [ :e | e return: e class name ].
		{ refused. inside isBound } ].
	self assert: #TransactionEffectError equals: refusal first.
	self deny: refusal last.
	self assert: #TransactionEffectError equals: (noted at: 1).
	self deny: inside isBound.
	"The next read runs the rule again."
	self assert: inside value notNil.
	self assert: #seeded equals: (noted at: 1).
	self assert: inside isBound
]
