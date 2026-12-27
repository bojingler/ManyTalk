"I am what one machine trusts and what it shows for itself (TESSERA §6.5.3, §6.5.4). Provisioning gives me the trust root's public key, the deployment, the lineage and the machine's own identity (suite:rootKey:deployment:lineage:machine:); from then on I hold the floor of highest sequence that I have met and verified, and the machine's own credential, with its issuer's and the name of its private key, once one is installed (installIssuer:credential:key:). authorities are the credentials of the identity authority's machine that I have met and that stand (takeAuthority:issuer:; TM7's slice 7g): a statement names the one that signed it (authorityNamed:), and one that the floor refuses leaves with it.

Whatever a peer or a store presents is judged here and nowhere else. issuerFrom: verifies an issuer under the trust root, for my deployment and lineage; meetFloor:issuer: installs a floor of higher sequence whole, or refuses it, and ignores any other; judge:issuer: verifies a machine credential under the issuer's key and the floor I then hold. Each signals TesseraTrustRefused, and I keep what I held.

A floor changes what stands, so whoever keeps channels, staged evidence or leases asks to be told of every one I install (whenFloorRises:), before anything more is judged.

What I install is durable before it is used, where I have a recorder (recorder:; TesseraTrustStore gives it): the block is given { #floor. signedIssuer. signedFloor }, { #credential. signedIssuer. signedCredential. keyName } or { #authority. signedIssuer. signedCredential } once it is judged, before I hold it and before those who watch are told, so that a machine that starts again never holds less than it acted on. A recorder that fails leaves me as I was.

I am one process's, never shared, and hold no private key: a key has a name (TesseraTrustSuite)."
Class {
	#name : #TesseraMachineTrust,
	#superclass : #IdentityObject,
	#instVars : [ 'suite', 'rootKey', 'deployment', 'lineage', 'machineId', 'issuer', 'credential', 'keyName', 'floor', 'watchers', 'recorder', 'authorities', 'credentialRecord', 'authorityRecord' ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraMachineTrust class >> suite: aSuite rootKey: aPublicKey deployment: aDeployment lineage: aLineage machine: aMachineId [
	"The trust of a machine as provisioning leaves it (§6.5.3, 'Provisioning'): no floor, and no credential."
	^ self new setSuite: aSuite rootKey: aPublicKey deployment: aDeployment lineage: aLineage machine: aMachineId
]

{ #category : #accessing }
TesseraMachineTrust >> credential [
	"The machine's own credential, or nil before its first enrollment."
	^ credential
]

{ #category : #accessing }
TesseraMachineTrust >> credentialRecord [
	"The record of the credential I hold, or nil: what a loop compares in each of its passes (TesseraConnections isBehind:). A credential computes its identity afresh from its bytes each time that it is asked, so I make the record once, as I install it."
	^ credentialRecord
]

{ #category : #accessing }
TesseraMachineTrust >> deployment [
	^ deployment
]

{ #category : #accessing }
TesseraMachineTrust >> floor [
	"The floor I hold, or nil before the first (§6.5.3, 'starting floor')."
	^ floor
]

{ #category : #'own credential' }
TesseraMachineTrust >> installIssuer: signedIssuer credential: signedCredential key: aKeyName [
	"Take the credential that signedCredential is as the machine's own, its private key named aKeyName and its issuer certified by signedIssuer, once it verifies as a peer's would and names this machine, and is recorded; TesseraTrustRefused otherwise, and I keep the one I hold. A channel open under the earlier one stays bound to it (§6.5.4, 'Rekeying is not renewal')."
	| itsIssuer its itsRecord |
	itsIssuer := self issuerFrom: signedIssuer.
	its := self judge: signedCredential issuer: itsIssuer.
	its machineId = machineId ifFalse: [ ^ TesseraTrustRefused new signal: 'a credential of another machine' ].
	itsRecord := TesseraCredentialRecord of: its.
	self record: { #credential. itsIssuer signed. its signed. aKeyName }.
	issuer := itsIssuer.
	credential := its.
	credentialRecord := itsRecord.
	keyName := aKeyName
]

{ #category : #accessing }
TesseraMachineTrust >> issuer [
	"The issuer of the credential I hold, or nil."
	^ issuer
]

{ #category : #judging }
TesseraMachineTrust >> issuerFrom: someBytes [
	"The issuer that the signed object someBytes certifies, verified under the trust root (§6.5.3, 'Trust descends in three steps'); TesseraTrustRefused otherwise. The bytes of the issuer whose credential I hold were verified when I took it and are not verified again: the trust root's signature is the slowest of all to check, and every opening carries it (R9.4)."
	| their |
	(issuer notNil and: [ issuer signed = someBytes ]) ifTrue: [ ^ issuer ].
	their := TesseraIssuer fromSigned: someBytes.
	self requireMine: their naming: 'an issuer'.
	^ their verifiedBy: suite rootKey: rootKey
]

{ #category : #judging }
TesseraMachineTrust >> judge: someBytes issuer: anIssuer [
	"The machine credential that the signed object someBytes is, once anIssuer's key verifies it and the floor I hold accepts it; TesseraTrustRefused otherwise. A floor that came with it is met first (meetFloor:issuer:; R9.4, 'Order of checks')."
	| its |
	its := TesseraCredential fromSigned: someBytes.
	self requireMine: its naming: 'a credential'.
	(self stands: its) ifFalse: [ ^ TesseraTrustRefused new signal: 'a credential that the floor refuses' ].
	^ its verifiedBy: suite issuerKey: anIssuer publicKey
]

{ #category : #accessing }
TesseraMachineTrust >> keyName [
	"The name of the private key of the credential I hold, or nil."
	^ keyName
]

{ #category : #accessing }
TesseraMachineTrust >> lineage [
	^ lineage
]

{ #category : #accessing }
TesseraMachineTrust >> machineId [
	^ machineId
]

{ #category : #floor }
TesseraMachineTrust >> meetFloor: someBytes issuer: anIssuer [
	"A floor statement reached this machine, from whatever source (§6.5.3, 'Epoch and floor'): the very bytes I hold say nothing new; any other is verified under anIssuer's key, whatever its sequence, since an opening is accepted only once all of it has verified (R9.4, 'Order of checks'); one whose sequence is not higher is then ignored, and one of a higher sequence recorded and installed whole, the authority's credentials that it refuses dropped, and those who watch told before I answer; TesseraTrustRefused, and I keep what I hold, where it is malformed, not mine, does not verify, or withdraws what the held one refuses (TesseraFloor replacing:). Answer the floor I then hold."
	| met next |
	(floor notNil and: [ floor signed = someBytes ]) ifTrue: [ ^ floor ].
	met := TesseraFloor fromSigned: someBytes.
	self requireMine: met naming: 'a floor'.
	met verifiedBy: suite issuerKey: anIssuer publicKey.
	(floor notNil and: [ (met supersedes: floor) not ]) ifTrue: [ ^ floor ].
	next := met replacing: floor.
	self record: { #floor. anIssuer signed. next signed }.
	floor := next.
	(authorities anySatisfy: [ :each | floor refuses: each ]) ifTrue: [
		self holdAuthorities: (authorities reject: [ :each | floor refuses: each ]) ].
	watchers do: [ :each | each value: floor ].
	^ floor
]

{ #category : #judging }
TesseraMachineTrust >> requireMine: anObject naming: aString [
	"Refuse an issuer, a floor, a credential or a context, named aString, of another suite, deployment or lineage than mine (§6.5.3: an issuer signs for one lineage and for no other)."
	(anObject suiteNumber = suite suiteNumber and: [ anObject deployment = deployment and: [ anObject lineage = lineage ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: aString , ' of another suite, deployment or lineage' ]
]

{ #category : #initialization }
TesseraMachineTrust >> setSuite: aSuite rootKey: aPublicKey deployment: aDeployment lineage: aLineage machine: aMachineId [
	suite := aSuite.
	rootKey := aPublicKey.
	deployment := aDeployment.
	lineage := aLineage.
	machineId := aMachineId.
	watchers := OrderedCollection new.
	authorities := #()
]

{ #category : #judging }
TesseraMachineTrust >> stands: aCredential [
	"Whether aCredential, verified before, stands at the floor I hold; without a floor none does."
	^ aCredential notNil and: [ floor notNil and: [ (floor refuses: aCredential) not ] ]
]

{ #category : #accessing }
TesseraMachineTrust >> suite [
	^ suite
]

{ #category : #floor }
TesseraMachineTrust >> whenFloorRises: aBlock [
	"Value aBlock with every floor I install from now on, before anything is judged under it: whoever holds channels, staged evidence or leases drops there what the floor refuses (§6.5.4, 'Ending')."
	watchers addLast: aBlock
]

{ #category : #recording }
TesseraMachineTrust >> recorder: aBlock [
	"Value aBlock with whatever I install from now on, before I hold it (my class comment names what it is given)."
	recorder := aBlock
]

{ #category : #recording }
TesseraMachineTrust >> record: anArray [
	recorder isNil ifFalse: [ recorder value: anArray ]
]

{ #category : #'instance creation' }
TesseraMachineTrust class >> suite: aSuite facts: someFacts [
	"The trust of a further Task of the machine whose trust answered someFacts (facts), its key pairs in the same directory. No trust object is shared between Tasks, and one alone keeps the machine's record: here a floor that is not held already is refused, since nothing may be acted on that the machine would not hold after a stop, until its owner gives it a recorder that sees to that (TesseraSharedTrust)."
	| trust |
	trust := self suite: aSuite rootKey: someFacts first deployment: (someFacts at: 2) lineage: (someFacts at: 3) machine: (someFacts at: 4).
	trust takeFacts: someFacts.
	trust recorder: [ :installed | TesseraTrustRefused new signal: 'a ' , installed first , ' that this process of the machine cannot record' ].
	^ trust
]

{ #category : #accessing }
TesseraMachineTrust >> facts [
	"What a further process of this machine needs to trust and show the same (suite:facts:): { rootKey. deployment. lineage. machineId. the signed issuer. the signed floor. the signed credential. the key's name. the authority's signed credentials that stand }, read-only and all public; nil before the machine holds a credential."
	credential isNil ifTrue: [ ^ nil ].
	^ { rootKey. deployment. lineage. machineId. issuer signed. floor signed. credential signed. keyName. (authorities collect: [ :each | each signed ]) asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #installing }
TesseraMachineTrust >> takeRenewal: aRenewal [
	"Install what the issuer answered to a renewal, or told a machine that stays, { the signed issuer. the newest signed floor. the signed credential. the rotation orders. the authority's own signed credential }, each judged as in an opening; whether a new credential came. The credential before the floor where the held floor accepts it, so that a floor which refuses the present one finds its successor in place. TesseraTrustRefused for a credential over another key: a renewal keeps the key (§6.5.3, 'Renewal')."
	| its new |
	its := self issuerFrom: aRenewal first.
	new := (credential notNil and: [ credential signed = (aRenewal at: 3) ]) not.
	(new and: [ (credential notNil and: [ (TesseraCredential fromSigned: (aRenewal at: 3)) publicKey = credential publicKey ]) not ])
		ifTrue: [ ^ TesseraTrustRefused new signal: 'a renewal over another key' ].
	new ifTrue: [ self installIssuer: aRenewal first credential: (aRenewal at: 3) key: keyName ].
	self meetFloor: (aRenewal at: 2) issuer: its.
	(self stands: credential) ifFalse: [ ^ TesseraTrustRefused new signal: 'a renewal that the floor beside it refuses' ].
	self takeAuthority: (aRenewal at: 5) issuer: its.
	^ new
]

{ #category : #accessing }
TesseraMachineTrust >> rootKey [
	"The public key of the trust root (§6.5.3)."
	^ rootKey
]

{ #category : #'identity authority' }
TesseraMachineTrust >> authorities [
	"The credentials of the identity authority's machine that this machine has met and that stand, the newest first, read-only: whoever holds a statement of the authority verifies it under the one that the statement names (§6.5.5, 'Verification'). Another Array each time that they change."
	^ authorities
]

{ #category : #'identity authority' }
TesseraMachineTrust >> authorityRecord [
	"The record of the first of my authorities, or nil: what a loop compares in each of its passes (TesseraConnections isBehind:), made once for each change of them."
	^ authorityRecord
]

{ #category : #'identity authority' }
TesseraMachineTrust >> holdAuthorities: someCredentials [
	"Hold someCredentials, the newest first, as my authorities."
	authorities := someCredentials asArray asReadOnlyCopy.
	authorityRecord := authorities isEmpty ifFalse: [ TesseraCredentialRecord of: authorities first ]
]

{ #category : #'identity authority' }
TesseraMachineTrust >> authorityNamed: anIdentity [
	"The standing credential of the identity authority's machine that has that identity, or nil."
	^ authorities detect: [ :each | each identity = anIdentity ] ifNone: [ nil ]
]

{ #category : #'identity authority' }
TesseraMachineTrust >> takeAuthority: signedCredential issuer: anIssuer [
	"The identity authority's machine shows signedCredential as its own: hold it beside its others that stand, once it verifies as a peer's would, holds the role and is recorded; whether it is new. Its earlier ones go on standing until the floor refuses them, and so do the statements signed under them. TesseraTrustRefused for any other, and I keep those I hold."
	| its |
	(authorities anySatisfy: [ :each | each signed = signedCredential ]) ifTrue: [ ^ false ].
	its := self judge: signedCredential issuer: anIssuer.
	(its hasRoleKind: 2 scope: nil) ifFalse: [ ^ TesseraTrustRefused new signal: 'a credential that is not the identity authority''s' ].
	self record: { #authority. anIssuer signed. its signed }.
	self holdAuthorities: ((authorities , { its }) sorted: [ :a :b | a epoch > b epoch or: [ a epoch = b epoch and: [ a == its ] ] ]).
	^ true
]

{ #category : #installing }
TesseraMachineTrust >> takeFacts: someFacts [
	"Hold what the machine's own trust answered (facts), each part judged here too: the credential before the floor where I hold a floor already, as at a renewal (takeRenewal:)."
	| its |
	its := self issuerFrom: (someFacts at: 5).
	floor isNil ifTrue: [ self meetFloor: (someFacts at: 6) issuer: its ].
	(credential notNil and: [ credential signed = (someFacts at: 7) ])
		ifFalse: [ self installIssuer: (someFacts at: 5) credential: (someFacts at: 7) key: (someFacts at: 8) ].
	self meetFloor: (someFacts at: 6) issuer: its.
	(someFacts at: 9) do: [ :each | self takeAuthority: each issuer: its ]
]
