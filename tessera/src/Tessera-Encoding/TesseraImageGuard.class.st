"I keep out of an image what no image may carry: an actor that serves a home, its log, the identity authority or the journal. A system that started from an image with a home in it would go on where the home stood, and so would a second system started from the same image: both would give out the same OIDs, the same effect IDs and the same sessions, and nothing could mend it afterwards (TESSERA §1.1.1, 'A restart, clone, or restored image MUST NOT resume allocation from an abandoned incarnation's range'; §2.1, 'Storage fault model'; §6.4.3).
standIn: is sent by the class side's newActorBehaviour: of each such actor, in the actor's first turn. It gives the actor a region of its own, empty, of the kind that an image cannot carry (OwnedRegion create; ADR-017 H), so that manytalk build, which alone saves images, ends with an error that names the actor. A home is therefore opened by the program that a system runs, and never in a class-side initialize of a project, which runs while its image is built. The region lasts as long as the actor and is not in its way."
Class {
	#name : #TesseraImageGuard,
	#superclass : #IdentityObject,
	#category : 'Tessera-Encoding'
}

{ #category : #guarding }
TesseraImageGuard class >> standIn: aBehaviour [
	"Have the running actor stay out of every image; answers aBehaviour, its behaviour."
	OwnedRegion create.
	^ aBehaviour
]
