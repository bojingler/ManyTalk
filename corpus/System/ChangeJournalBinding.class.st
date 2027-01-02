"I am one of ChangeJournal's dynamic bindings — the writer, the origin, whether a change is the tools' (ChangeJournal writer:during:, origin:during:, origin:throughTools:during:) — guarded against a workspace's evaluation (the re-review of slice WS-MV3; ADR-035 K.3, K.4 item 6): while the current writer is an MCP workspace's evaluation or test run ('evaluation in workspace w…', ChangeJournal isWorkspaceEvaluation), value:during: refuses to bind another value, before the block runs, with CodeChangeConflict, so that an evaluation cannot pose as another writer — the tools, a browser tab, another workspace — and install over another writer's method unasked. The same value is bound as before; the host's and the endpoint's own code, the tools' turn (PackageManager's process) and a browser tab's evaluation are never refused. Since the guard is in the binding, reading it through reflection (classVarNamed:) gives no way around value:during:.

Since slice WS-MV3b (WS-MV3's follow-ups): my primitive methods privateBind: and privateUnbind refuse the same way when anything but DynamicBinding's own methods — value:during:, which checked first, and the restore its ensure: block makes — sends them (isBindingsOwnCaller:), as the private code-modification methods are closed (WS-MV1's review, M1), so that a direct send cannot rebind or unbind the writer either; An actor an evaluation spawned starts every turn with the evaluation's values bound (its initialization environment, ChangeJournalCarrier), so the guard holds there too. What stays outside the guard: a method an evaluation installs into DynamicBinding itself, the class the exemption names (announced, as WS-MV1's residue is)."
Class {
	#name : #ChangeJournalBinding,
	#superclass : #DynamicBinding,
	#category : 'System'
}

{ #category : #accessing }
ChangeJournalBinding >> value: anObject during: aBlock [
	"As DynamicBinding's, refused with CodeChangeConflict when a workspace's evaluation would bind another value than the current one."
	(anObject ~= self value and: [ ChangeJournal isWorkspaceEvaluation ]) ifTrue: [ ^ self refuse ].
	^ super value: anObject during: aBlock
]

{ #category : #accessing }
ChangeJournalBinding >> trueDuring: aBlock [
	"aBlock's value with me bound to true, which a workspace's evaluation may not do itself: SystemChangeNotifier notify: and changing:during:, in whichever process they run, and nobody else. They have judged there who announces the change (ChangeJournal announcement)."
	| caller |
	caller := self methodOfCaller: thisContext sender.
	(caller notNil and: [ #(#notify: #changing:during:) anySatisfy: [ :each | (SystemChangeNotifier class compiledMethodAt: each ifAbsent: [ nil ]) == caller ] ]) ifFalse: [ ^ self refuse ].
	^ super value: true during: aBlock
]

{ #category : #accessing }
ChangeJournalBinding >> valueOfSender [
	"In an actor's turn, what the process that sent the turn's message had me bound to when it sent it, or nil: where it had
	nothing bound, in a child of the turn, and outside a turn. The runtime notes it as it accepts the message, so it is no
	argument that the sender could fill in, whichever way it sent the message."
	<primitive: #actorSenderBinding>
	^ nil
]

{ #category : #private }
ChangeJournalBinding >> privateBind: anObject [
	"DynamicBinding's primitive method, refused with CodeChangeConflict, before any effect, when a workspace's evaluation sends it from anywhere but DynamicBinding's own methods to bind another value (slice WS-MV3b: closed as the private code-modification methods are)."
	((self isBindingsOwnCaller: thisContext sender) not and: [ anObject ~= self value and: [ ChangeJournal isWorkspaceEvaluation ] ]) ifTrue: [ ^ self refuse ].
	^ super privateBind: anObject
]

{ #category : #private }
ChangeJournalBinding >> privateUnbind [
	"DynamicBinding's primitive method, refused as privateBind: is when a workspace's evaluation sends it from anywhere but DynamicBinding's own methods: unbound, I would answer no writer (slice WS-MV3b)."
	((self isBindingsOwnCaller: thisContext sender) not and: [ ChangeJournal isWorkspaceEvaluation ]) ifTrue: [ ^ self refuse ].
	^ super privateUnbind
]

{ #category : #private }
ChangeJournalBinding >> isBindingsOwnCaller: aContextOrNil [
	"Whether aContextOrNil runs a method — a block's home method — of DynamicBinding or of mine, compared by identity: value:during:, which checks the value first, and the restore its ensure: block makes."
	| code class |
	code := self methodOfCaller: aContextOrNil.
	code isNil ifTrue: [ ^ false ].
	class := code methodClass.
	^ class == DynamicBinding or: [ class == ChangeJournalBinding ]
]

{ #category : #private }
ChangeJournalBinding >> methodOfCaller: aContextOrNil [
	"The method that aContextOrNil runs, a block's home method, or nil."
	| var code |
	aContextOrNil isNil ifTrue: [ ^ nil ].
	code := aContextOrNil method.
	(code isKindOf: CompiledMethod) ifFalse: [ code := [ code method ] on: Error do: [ :error | error return: nil ] ].
	^ (code isKindOf: CompiledMethod) ifTrue: [ code ] ifFalse: [ nil ]
]

{ #category : #private }
ChangeJournalBinding >> refuse [
	"The refusal of a workspace's evaluation's rebinding."
	^ CodeChangeConflict signal: 'an evaluation or a test run in an MCP workspace cannot name another writer, origin or way of change (ChangeJournal writer:during:, origin:during:, the binding''s privateBind: and privateUnbind): what it changes is its workspace''s evaluation''s. A method another writer changed last is saved with save_method on its base, which asks the user'
]
