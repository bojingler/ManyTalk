"I carry an evaluation's writer and workspace into the turns of an actor it spawns (slice WS-MV3b; ADR-035 K.4 item 6, WS-MV3's follow-up 1: an actor or a process an evaluation starts changes code for the evaluation, so that its installs are checked as the evaluation's are). A process the evaluation starts — a future, a Task, a scope's fork — inherits the change journal's bindings as a child does (DynamicBinding); an actor's turns start fresh, with the dynamic bindings of the actor's declared initialization environment (spec §13.3, which ADR-017's open question 5 left empty until a use appeared), so Actor class >> spawn:with:, when the spawning process runs an evaluation (ChangeJournal isEvaluation), spawns me as the init turn's behaviour class with the real class, its arguments, the writer and the workspace as my arguments (spec:for:).

My init turn declares the writer and the workspace as the actor's initialization environment (Actor class >> declareEnvironment:, which only an init turn does, once: no later turn and no other process relabels the actor, the review's m2), so that every later turn starts with them bound and every child it creates inherits them (the review's m3); it binds them itself — ChangeJournal origin:writer:throughTools:during: — and evaluates the real class's newActorBehaviour: under them, whose answer is the behaviour every later turn runs: my class is never the behaviour. No instances."
Class {
	#name : #ChangeJournalCarrier,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #'instance creation' }
ChangeJournalCarrier class >> new [
	^ self shouldNotImplement
]

{ #category : #spawning }
ChangeJournalCarrier class >> spec: anActorSpecOrNil for: aBehaviourClass [
	"The spec that spawns me for aBehaviourClass: anActorSpecOrNil's fields, its arguments replaced by { aBehaviourClass. the original arguments. the writer. the workspace } — read-only, so that they cross into the init turn as its arguments did (an argument that does not refuses the spawn as before)."
	| spec carried |
	spec := anActorSpecOrNil ifNil: [ ActorSpec named: nil ].
	carried := { aBehaviourClass. spec arguments. ChangeJournal writer. ChangeJournal origin } asReadOnlyCopy.
	^ spec withArguments: carried
]

{ #category : #'actor behaviour' }
ChangeJournalCarrier class >> newActorBehaviour: aCarried [
	"The init turn: the real class's behaviour, made under the evaluation's writer and workspace, which the actor carries into its later turns from now on."
	| behaviourClass arguments writer origin |
	behaviourClass := aCarried at: 1.
	arguments := aCarried at: 2.
	writer := aCarried at: 3.
	origin := aCarried at: 4.
	Actor declareEnvironment: (ChangeJournal environmentOf: writer origin: origin).
	^ ChangeJournal origin: origin writer: writer throughTools: false during: [
		behaviourClass newActorBehaviour: arguments ]
]
