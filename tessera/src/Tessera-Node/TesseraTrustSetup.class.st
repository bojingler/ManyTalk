"I am the steps by which an operator gives a deployment its keys, credentials and first floor out of band (TESSERA §7.1, 'Credentials in Phase 0a'; §6.5.3, 'Trust descends in three steps'; TM7's slice 7e), each run in a process of its own on the machine it belongs to: manytalk run --project tessera --kernel corpus --build-dir <b> --data-dir <d> --keys-dir <k> --eval ""TesseraTrustSetup here makeRoot"". here works on the process's directories (SystemData, SystemTrust).

In their order: makeRoot on the root's machine, which need not be on any network; makeIssuerFor:machine:root: on the authority's; certifyIssuer: on the root's again; beginIssuer:voters:leaseMillis:homes: on the authority's; and for each other machine makeMachine:deployment:issuerMachine:root: there, admit:roles: on the authority's, install: there. A machine that is to enroll by itself (§6.5.3, 'Enrollment'; slice 7f) takes others in their place: makeEnrollmentSecret on the authority's machine, once; expect:roles: there, takeIn: on the machine, and forget: on the authority's; its process does the rest (TesseraCredentialKeeper). replaceLostMasterSecret is for an authority that has lost its enrollment master secret: each machine is given a new secret, and takes it in by the same step. The authority's own process must not run beside its steps: a data directory has one process.

Between the steps the operator carries files from one data directory to another. All but one are public, and a changed one is found: each is one record with its checksum, { kind. fields... }, and what matters in it is signed. Two things a signature cannot show, and the operator compares them by eye: the digest of the trust root's public key, which every step that takes it answers, and the digest of the issuer's request, before the root signs it. The one that is not public is a machine's enrollment secret, a file of the authority's directory of secrets (manytalk run --secrets-dir), which goes to that machine's and to nobody else.

Each step may be run again: it makes no second key, issuer or credential, and answers the same."
Class {
	#name : #TesseraTrustSetup,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'suite' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraTrustSetup class >> disk: aDisk suite: aSuite [
	^ self new setDisk: aDisk suite: aSuite
]

{ #category : #bounds }
TesseraTrustSetup class >> fileBound [
	"No file of mine is longer: 1 MiB."
	^ 1024 * 1024
]

{ #category : #'instance creation' }
TesseraTrustSetup class >> here [
	"The steps on this process's directories, under TS-1."
	^ self disk: SystemData suite: TesseraSignedSuite new
]

{ #category : #names }
TesseraTrustSetup class >> rootKeyName [
	"The name of the trust root's key pair on its machine."
	^ 'root'
]

{ #category : #authority }
TesseraTrustSetup >> admit: aFileName roles: someRoles [
	"On the authority's machine: record the machine that the request aFileName names, with someRoles (TesseraTrustRecords replicaOfGroup: and the others), certify its key, and write <machine>.cred for it to install."
	| request authority issued |
	request := self fieldsOf: aFileName kind: 'machine request' count: 4.
	authority := TesseraAuthorityMain issuingAuthorityOn: disk suite: suite.
	(request first = authority deployment and: [ (request at: 2) = authority lineage ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'a request for another deployment or lineage' ].
	issued := authority admit: (request at: 3) over: (request at: 4) roles: someRoles.
	self write: (request at: 3) utf8Decoded , '.cred' kind: 'credential' fields: issued.
	^ self credentialLine: (TesseraCredential fromSigned: (issued at: 3))
]

{ #category : #authority }
TesseraTrustSetup >> beginIssuer: aFileName voters: aCount leaseMillis: aMillis homes: aHomeCount [
	"On the authority's machine: begin its journal with the deployment's genesis (TesseraAuthorityMain) and the issuer that the root certified in aFileName, the first floor and this machine's own credential."
	| authority |
	authority := TesseraAuthorityMain issuingAuthorityOn: disk suite: suite voters: aCount leaseMillis: aMillis.
	authority beginWith: (self fieldsOf: aFileName kind: 'issuer' count: 1) first.
	authority ensureGenesisHomes: aHomeCount.
	^ self credentialLine: authority credential
]

{ #category : #'trust root' }
TesseraTrustSetup >> certifyIssuer: aFileName [
	"On the root's machine: sign the issuer that the request aFileName names, into issuer.cert, and answer the request's digest, which must be the one that the authority's machine answered. This directory certifies one issuer: another request is refused, since two issuers of one lineage would be two authorities (§6.5.3)."
	| request |
	request := self fieldsOf: aFileName kind: 'issuer request' count: 3.
	(disk sizeOf: 'issuer.cert') isNil ifFalse: [ | earlier |
		earlier := TesseraIssuer fromSigned: (self fieldsOf: 'issuer.cert' kind: 'issuer' count: 1) first.
		(TesseraTce encode: { earlier deployment. earlier lineage. earlier publicKey }) = (TesseraTce encode: request)
			ifFalse: [ ^ TesseraTrustRefused new signal: 'another issuer was certified here' ].
		^ self requestLine: request ].
	self write: 'issuer.cert' kind: 'issuer' fields: {
		suite
			signRecord: (TesseraTrustRecords issuerSuite: suite suiteNumber deployment: request first lineage: (request at: 2) publicKey: (request at: 3))
			key: self class rootKeyName }.
	^ self requestLine: request
]

{ #category : #answers }
TesseraTrustSetup >> credentialLine: aCredential [
	^ 'credential of ' , aCredential machineId utf8Decoded , ', epoch ' , aCredential epoch printString , ', ' , (self digestLine: aCredential signed)
]

{ #category : #answers }
TesseraTrustSetup >> digestLine: someBytes [
	"The digest of someBytes in hexadecimal, in groups of eight, for an eye to compare."
	| hex |
	hex := TesseraTce hexOf: (suite digest: someBytes).
	^ (1 to: hex size by: 8) inject: '' into: [ :line :start | line , (start = 1 ifTrue: [ '' ] ifFalse: [ ' ' ]) , (hex copyFrom: start to: start + 7) ]
]

{ #category : #files }
TesseraTrustSetup >> fieldsOf: aFileName kind: aString count: aCount [
	"The fields of the file, whole and of that kind and of my suite; TesseraTrustRefused otherwise."
	| size body parts |
	size := disk sizeOf: aFileName.
	size isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'no file ' , aFileName ].
	size > self class fileBound ifTrue: [ ^ TesseraTrustRefused new signal: 'too long: ' , aFileName ].
	body := TesseraFileStore bodyOfRecord: (disk read: aFileName from: 0 count: size).
	parts := body isNil ifTrue: [ nil ] ifFalse: [ [ TesseraTce decode: body ] on: TesseraEncodingError do: [ :e | e return: nil ] ].
	(parts isArray and: [ parts size = (aCount + 2) and: [ parts first = aString utf8Encoded and: [ (parts at: 2) = suite suiteNumber ] ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'damaged, or no ' , aString , ' of this suite: ' , aFileName ].
	^ parts copyFrom: 3 to: parts size
]

{ #category : #machines }
TesseraTrustSetup >> install: aFileName [
	"On a machine: judge the issuer, the floor and the credential in aFileName as a peer's, and hold them (TesseraTrustStore)."
	| given store |
	given := self fieldsOf: aFileName kind: 'credential' count: 3.
	store := self store.
	store isProvisioned ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine is not provisioned' ].
	(store trust credential notNil and: [ store trust credential signed = (given at: 3) ])
		ifFalse: [ store installIssuer: given first floor: (given at: 2) credential: (given at: 3) ].
	^ self credentialLine: store trust credential
]

{ #category : #authority }
TesseraTrustSetup >> makeIssuerFor: aDeploymentName machine: aMachineName root: aFileName [
	"On the authority's machine: provision it under the root's public key in aFileName, make the issuer's key pair and the machine's own, and write the request issuer.req for the root. Answers the root's digest and the request's."
	| public store name request |
	public := (self fieldsOf: aFileName kind: 'root' count: 1) first.
	store := self provision: aMachineName deployment: aDeploymentName issuerMachine: aMachineName root: public.
	name := TesseraTrustSuite issuerKeyName.
	request := {
		store trust deployment.
		store trust lineage.
		(suite holdsKey: name) ifTrue: [ suite publicKeyOf: name ] ifFalse: [ suite makeKey: name ] }.
	self write: 'issuer.req' kind: 'issuer request' fields: request.
	^ (self rootLine: public) , '; ' , (self requestLine: request)
]

{ #category : #machines }
TesseraTrustSetup >> makeMachine: aMachineName deployment: aDeploymentName issuerMachine: anotherName root: aFileName [
	"On a machine: provision it under the root's public key in aFileName, make its key pair, and write the request <machine>.req for the authority, whose machine is anotherName. Answers the root's digest."
	| public store name |
	public := (self fieldsOf: aFileName kind: 'root' count: 1) first.
	store := self provision: aMachineName deployment: aDeploymentName issuerMachine: anotherName root: public.
	name := store trust keyName isNil ifTrue: [ store keyNames last ] ifFalse: [ store trust keyName ].
	self write: aMachineName , '.req' kind: 'machine request' fields: { store trust deployment. store trust lineage. store trust machineId. store publicKeyOf: name }.
	^ self rootLine: public
]

{ #category : #'trust root' }
TesseraTrustSetup >> makeRoot [
	"On the root's machine: its key pair, and the file root.pub with the public key. Answers the key's digest, which the operator notes down and compares at every step that takes the file."
	| name public |
	name := self class rootKeyName.
	public := (suite holdsKey: name) ifTrue: [ suite publicKeyOf: name ] ifFalse: [ suite makeRootKey: name ].
	self write: 'root.pub' kind: 'root' fields: { public }.
	^ self rootLine: public
]

{ #category : #private }
TesseraTrustSetup >> provision: aMachineName deployment: aDeploymentName issuerMachine: anotherName root: aPublicKey [
	"This machine's trust store, provisioned so for the first time, with one key pair at least."
	| store |
	store := self store.
	store provisionRootKey: aPublicKey deployment: aDeploymentName utf8Encoded lineage: 1 machine: aMachineName utf8Encoded issuerMachine: anotherName utf8Encoded number: 1.
	store keyNames isEmpty ifTrue: [ store makeKey ].
	^ store
]

{ #category : #answers }
TesseraTrustSetup >> requestLine: someFields [
	^ 'issuer request ' , (self digestLine: (TesseraTce encode: someFields))
]

{ #category : #answers }
TesseraTrustSetup >> rootLine: aPublicKey [
	^ 'trust root ' , (self digestLine: aPublicKey)
]

{ #category : #initialization }
TesseraTrustSetup >> setDisk: aDisk suite: aSuite [
	disk := aDisk.
	suite := aSuite
]

{ #category : #private }
TesseraTrustSetup >> store [
	^ TesseraTrustStore on: (TesseraTrustJournal onDisk: disk) suite: suite
]

{ #category : #files }
TesseraTrustSetup >> write: aFileName kind: aString fields: someFields [
	disk replace: aFileName bytes: (TesseraFileStore recordOf: (TesseraTce encode: { aString utf8Encoded. suite suiteNumber } , someFields))
]

{ #category : #authority }
TesseraTrustSetup >> makeEnrollmentSecret [
	"On the authority's machine, once, for a deployment whose machines enroll in band (§6.5.3, 'The enrollment record'): the enrollment master secret, in the directory of secrets, which then belongs to the authority's process too. Answers whether it was made or was there. TesseraAuthorityRefused where the journal shows that one was made before and is missing: another in its place would derive other secrets than the machines hold, under the same numbers (replaceLostMasterSecret)."
	| name |
	name := TesseraTrustSuite masterSecretName.
	(suite holdsSecret: name) ifTrue: [ ^ 'the enrollment master secret is here' ].
	((TesseraAuthorityMain journalOn: disk) size > 0 and: [ (TesseraAuthorityMain issuingAuthorityOn: disk suite: suite) issuer hasGivenSecrets ])
		ifTrue: [ ^ TesseraAuthorityRefused new signal: 'machines hold secrets of an enrollment master secret that is missing here (replaceLostMasterSecret)' ].
	suite makeSecret: name.
	^ 'the enrollment master secret was made'
]

{ #category : #authority }
TesseraTrustSetup >> expect: aMachineName roles: someRoles [
	"On the authority's machine, whose process does not run: provision the machine for someRoles (expect:roles:by:)."
	(suite holdsSecret: TesseraTrustSuite masterSecretName) ifFalse: [ ^ TesseraTrustRefused new signal: 'no enrollment master secret (makeEnrollmentSecret)' ].
	^ self expect: aMachineName roles: someRoles by: (TesseraAuthorityMain issuingAuthorityOn: disk suite: suite)
]

{ #category : #authority }
TesseraTrustSetup >> forget: aSecretName [
	"On the authority's machine, once the secret was carried to its machine: remove its file here. The issuer needs none: it derives each from the master secret."
	aSecretName = TesseraTrustSuite masterSecretName ifTrue: [ ^ TesseraTrustRefused new signal: 'the master secret stays' ].
	suite destroySecret: aSecretName.
	^ 'removed ' , aSecretName
]

{ #category : #machines }
TesseraTrustSetup >> takeIn: aFileName [
	"On a machine, whose process does not run: take in what the operator carried here, a provisioning or a new secret (replaceLostMasterSecret). The file says whether the issuer's record of this machine holds a certified key (§6.5.3, 'A new secret'). Where it does, the machine takes the number alone, and its key pair and a key rotation under way stay. Where it does not, the machine has not enrolled since it was last provisioned: it is provisioned as the file says and makes a key pair for its first enrollment, and one that it had is not asked for again. Answers the root's digest, which the operator compares, whether the secret is here, and what becomes of the key pair under any number but the first. The machine's process enrolls when it starts, where it has to (TesseraCredentialKeeper)."
	| given store stays |
	given := self fieldsOf: aFileName kind: 'provisioning' count: 7.
	(#(true false) includes: (given at: 7)) ifFalse: [ ^ TesseraTrustRefused new signal: 'written by an earlier version, and to be written anew: ' , aFileName ].
	store := self store.
	stays := given at: 7.
	stays
		ifTrue: [ store takeNumber: (given at: 6) of: (given copyFrom: 1 to: 5) ]
		ifFalse: [ store provisionRootKey: given first deployment: (given at: 2) lineage: (given at: 3) machine: (given at: 4) issuerMachine: (given at: 5) number: (given at: 6) ].
	store keyToEnroll.
	^ (self rootLine: given first) , '; the secret ' , store secretName
		, ((suite holdsSecret: store secretName) ifTrue: [ ' is here' ] ifFalse: [ ' is still to be carried here' ])
		, (stays ifTrue: [ '; its key pair stays' ] ifFalse: [ (given at: 6) > 1 ifTrue: [ '; it takes a new key pair' ] ifFalse: [ '' ] ])
]

{ #category : #authority }
TesseraTrustSetup >> expect: aMachineName roles: someRoles by: anAuthority [
	"Provision the machine for someRoles at anAuthority, over the authority's directories, and write what the operator carries to it (handOver:number:by:). Run again before the machine enrolled it answers the same. The authority's process does this while it runs, for an operator that asks over a channel (TesseraAdministrator): the secret stays on this machine even so."
	self class nameFrom: aMachineName utf8Encoded.
	self checkMasterSecret.
	^ self handOver: aMachineName number: (anAuthority expect: aMachineName utf8Encoded roles: someRoles) by: anAuthority
]

{ #category : #authority }
TesseraTrustSetup >> handOver: aMachineName number: number by: anAuthority [
	"Write what the operator carries to the machine that anAuthority provisioned under number: <machine>.prov, which is public, and in the directory of secrets its enrollment secret (§6.5.3, 'Provisioning'). The secret's file is the one thing in all the steps that nobody else may see; forget: removes it here once it was carried. The .prov says, too, whether the machine's record holds a certified key, by which the machine keeps its key pair or makes one (takeIn:)."
	| name |
	name := TesseraTrustSuite secretNameOfMachine: aMachineName utf8Encoded provisioning: number.
	(suite holdsSecret: name) ifFalse: [
		suite
			deriveSecret: name
			from: TesseraTrustSuite masterSecretName
			info: (TesseraTce encode: (TesseraTrustRecords
				enrollmentSecretSuite: suite suiteNumber
				deployment: anAuthority deployment
				lineage: anAuthority lineage
				machine: aMachineName utf8Encoded
				provisioning: number)) ].
	self
		write: aMachineName , '.prov'
		kind: 'provisioning'
		fields: { anAuthority trust rootKey. anAuthority deployment. anAuthority lineage. aMachineName utf8Encoded. anAuthority trust machineId. number. (anAuthority issuer enrollmentOf: aMachineName utf8Encoded) certifiedKey notNil }.
	^ 'provisioned ' , aMachineName , ' under number ' , number printString , ', its secret ' , name
]

{ #category : #authority }
TesseraTrustSetup >> sessionRate: aCount [
	"On the authority's machine, whose process does not run: state the deployment's session rate, at most aCount sessions to one caller in any minute (TesseraAuthority sessionRate:; §1.5 L821). It holds until it is stated anew."
	(TesseraAuthorityMain issuingAuthorityOn: disk suite: suite) sessionRate: aCount.
	^ 'at most ' , aCount printString , ' sessions a minute to one caller'
]

{ #category : #authority }
TesseraTrustSetup >> checkMasterSecret [
	(suite holdsSecret: TesseraTrustSuite masterSecretName) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'no enrollment master secret (makeEnrollmentSecret)' ]
]

{ #category : #authority }
TesseraTrustSetup class >> nameFrom: someBytes [
	"The name of a machine that these steps provision, from its UTF-8 bytes: files are named after it, here and on the machine, so it is 1 to 100 letters, digits, dots, hyphens and underscores of ASCII, the first of them no dot. TesseraAuthorityRefused for any other, before anything is recorded."
	((someBytes size between: 1 and: 100) and: [
		someBytes first ~= 46 and: [
			someBytes allSatisfy: [ :each |
				(each between: 48 and: 57) or: [ (each between: 65 and: 90) or: [ (each between: 97 and: 122) or: [ each = 45 or: [ each = 46 or: [ each = 95 ] ] ] ] ] ] ] ])
		ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a machine''s name is 1 to 100 letters, digits, dots, hyphens and underscores' ].
	^ someBytes utf8Decoded
]

{ #category : #authority }
TesseraTrustSetup >> replaceLostMasterSecret [
	"On the authority's machine, whose process does not run, where the enrollment master secret is lost and was not disclosed (§6.5.3, 'A new secret'): make another in its place and give every machine whose record is enabled a new secret. The numbers are raised first, in one record of the journal (TesseraIssuerRecords giveNewSecrets), then the master secret is made, then the files are written that the operator carries to each machine, as at its provisioning (handOver:number:by:); there the step is takeIn:, and a machine that has enrolled keeps its key pair. Nothing is revoked, and the machines go on renewing meanwhile.

	A master secret that is here is never replaced: TesseraAuthorityRefused where it is and no new secrets were given, and without a directory of secrets, in which every secret would seem lost. After a stop, or for a file that went missing, run it again: with the new master secret there it raises nothing and writes every file again; where the stop came before that was made, the numbers go up once more, which costs nothing, since nobody had a secret under them. Answers what is to be carried where; a machine that was admitted under a name that these steps cannot give to a file is named at the end."
	| name authority given left |
	name := TesseraTrustSuite masterSecretName.
	suite keepsSecrets ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this process has no directory of secrets' ].
	authority := TesseraAuthorityMain issuingAuthorityOn: disk suite: suite.
	(suite holdsSecret: name)
		ifTrue: [ authority issuer machinesWithNewSecrets isEmpty ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the enrollment master secret is here, and stays' ] ]
		ifFalse: [
			authority issuer giveNewSecrets.
			suite makeSecret: name ].
	given := OrderedCollection new.
	left := OrderedCollection new.
	authority issuer machinesWithNewSecrets do: [ :each |
		each machineId = authority trust machineId ifFalse: [ | machine |
			machine := [ self class nameFrom: each machineId ] on: TesseraAuthorityRefused do: [ :e | e return: nil ].
			machine isNil
				ifTrue: [ left add: each machineId utf8Decoded ]
				ifFalse: [
					self handOver: machine number: each provisioning by: authority.
					given add: machine , '.prov and ' , (TesseraTrustSuite secretNameOfMachine: each machineId provisioning: each provisioning) ] ] ].
	^ 'a new enrollment master secret; to carry: ' , (self listOf: given) , (left isEmpty ifTrue: [ '' ] ifFalse: [ '; no files for ' , (self listOf: left) ])
]

{ #category : #answers }
TesseraTrustSetup >> listOf: someWords [
	"someWords with commas between them, or that there are none."
	someWords isEmpty ifTrue: [ ^ 'nothing' ].
	^ (2 to: someWords size) inject: someWords first into: [ :line :index | line , ', ' , (someWords at: index) ]
]
