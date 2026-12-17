"A supplier that states what is not its own (TESSERA §7.2 L2321; §1.2 rule 4: the statement names the stager's recovery lineage and timeline, and the position of the answer; TM5's slice 5h3), on the ground of TesseraStagingCase in a world whose suppliers can misstate (TesseraMisstatingWorld, setUp): every replica of the case's home states another recovery lineage, or another timeline, in its answers with objects, which its machine signs as it signs every answer, so the stager receives the catalogue with a valid checksum and flag under a statement that verifies. Staging refuses it: the attempt ends NotAdmitted(UnstagedDependency) and nothing is staged from it; once the replicas state their own again, a new key commits. L2321's third case, a publication position beyond the checkout cut, does not arise in Phase 0, which has no checkouts: the port checks that the statement's position is the answer's revision and that every item was published at or before it (TesseraHome areMembersOf:staging:root:position:)."
Class {
	#name : #TesseraMisstatedSupplierTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraMisstatedSupplierTest >> assertAMisstatedAnswerIsRefused: anAspect [
	"Every replica of the case's home misstates anAspect: an attempt at a stager that reads its catalogue, declared, ends NotAdmitted(UnstagedDependency); once they state their own again, a new key commits and reads the catalogue's label."
	| stager catalogue refused committed |
	stager := self stager: self places: 4.
	catalogue := self publish: #publishCatalogue:of: with: #(1 8) token: 'c'.
	#(1 2 3) do: [ :node | self fault: { #misstate. node. configuration home. anAspect } asReadOnlyCopy ].
	self runFor: 10.
	refused := self responseOn: (self at: stager send: #labelOf: with: { self standInOf: catalogue } reading: { self standInOf: catalogue } testing: #() token: 'misstated' attempt: 1) after: 3000.
	self assert: refused isRefused: #UnstagedDependency.
	#(1 2 3) do: [ :node | self fault: { #misstate. node. configuration home. nil } asReadOnlyCopy ].
	self runFor: 10.
	committed := self responseOn: (self at: stager send: #labelOf: with: { self standInOf: catalogue } reading: { self standInOf: catalogue } testing: #() token: 'stated' attempt: 1) after: 3000.
	self assert: (committed notNil and: [ committed isCommitted ]) description: 'not committed: ' , committed printString.
	self assert: 'catalogue' equals: committed result
]

{ #category : #running }
TesseraMisstatedSupplierTest >> setUp [
	"TesseraGroupCase's, on a world whose suppliers can misstate (TesseraMisstatingWorld)."
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'tessera-group' utf8Encoded ])) reference.
	self prepare: authority.
	configuration := self newHomeConfiguration.
	world := TesseraMisstatingWorld spawnSeed: self seed groups: self groupCount voters: 3 timing: self timing delays: self delays.
	self usesLeases ifTrue: [ (world request: #useAuthority:seed:timing: withArguments: { authority. self seed. self authorityTiming } asReadOnlyCopy) observation value ].
	self prepareWorld.
	(world request: #startWithQuota: with: self storeQuota) observation value.
	self runFor: self electionTicks.
	root := self openHome: configuration.
	target := RemoteStandIn for: (Smalltalk at: self rootClass) oid: root oid timeline: 1.
	alice := TesseraSession issuedBy: authority to: 'alice' utf8Encoded.
	bob := TesseraSession issuedBy: authority to: 'bob' utf8Encoded
]

{ #category : #tests }
TesseraMisstatedSupplierTest >> testASupplierThatStatesAnotherLineageIsRefused [
	"§7.2 L2321: 'A supplier that states a different recovery lineage … offers an object with a valid checksum and flag. Staging must refuse it.'"
	self assertAMisstatedAnswerIsRefused: #lineage
]

{ #category : #tests }
TesseraMisstatedSupplierTest >> testASupplierThatStatesAnotherTimelineIsRefused [
	"§7.2 L2321: 'A supplier that states … a non-ancestor timeline … offers an object with a valid checksum and flag. Staging must refuse it.' Phase 0 has one timeline and no ancestors, so any other is not one."
	self assertAMisstatedAnswerIsRefused: #timeline
]
