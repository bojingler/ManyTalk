"I am one of ChangeJournal's dynamic bindings — the writer, the origin, whether a change is the tools' (ChangeJournal writer:during:, origin:during:, origin:throughTools:during:) — guarded against a workspace's evaluation (the re-review of slice WS-MV3; ADR-035 K.3, K.4 item 6): while the current writer is an MCP workspace's evaluation or test run ('evaluation in workspace w…', ChangeJournal isWorkspaceEvaluation), value:during: refuses to bind another value, before the block runs, with CodeChangeConflict, so that an evaluation cannot pose as another writer — the tools, a browser tab, another workspace — and install over another writer's method unasked. The same value is bound as before; the host's and the endpoint's own code, the tools' turn (PackageManager's process) and a browser tab's evaluation are never refused. Since the guard is in the binding, reading it through reflection (classVarNamed:) gives no way around value:during:; privateBind:, a private primitive method, and an actor spawned by the evaluation, whose turns start with no writer, remain outside this guard (the slice's notes, follow-ups)."
Class {
	#name : #ChangeJournalBinding,
	#superclass : #DynamicBinding,
	#category : 'System'
}

{ #category : #accessing }
ChangeJournalBinding >> value: anObject during: aBlock [
	"As DynamicBinding's, refused with CodeChangeConflict when a workspace's evaluation would bind another value than the current one."
	(anObject ~= self value and: [ ChangeJournal isWorkspaceEvaluation ]) ifTrue: [
		^ CodeChangeConflict signal: 'an evaluation or a test run in an MCP workspace cannot name another writer, origin or way of change (ChangeJournal writer:during:, origin:during:): what it changes is its workspace''s evaluation''s. A method another writer changed last is saved with save_method on its base, which asks the user' ].
	^ super value: anObject during: aBlock
]
