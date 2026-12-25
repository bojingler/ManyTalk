"The trust suite of the branch TESSERA (ADR-T01 F row H8; slice tessera-hood-trust) through SystemTrust, on the scratch directories manytalk test grants every run: a pair of each scheme made, used, listed and destroyed; a signature refused for every part that is not the signed one, one half of a composite among them; a name that is taken; the check inside a transaction and the refusal of everything else there; an enrollment's code by the machine's secret and by the issuer's master; the arguments refused before the host is asked; and texts without a key or a path. The run's tests and seeds share the directories, so each test names its own keys and destroys them first and last. Under a command that grants none every test that needs a key skips. The algorithms' known answers, the files' damage and the directories' rights are mt-trust's to test (crates/mt-trust), since the image can neither bring a key nor touch its file."
Class {
	#name : #SystemTrustTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #running }
SystemTrustTest >> needKeys [
	SystemTrust hasKeys ifFalse: [ self skip: 'no directory of keys is granted (manytalk test grants a scratch one, manytalk run --keys-dir one)' ]
]

{ #category : #running }
SystemTrustTest >> needSecrets [
	SystemTrust hasSecrets ifFalse: [ self skip: 'no directory of secrets is granted (manytalk test grants a scratch one, manytalk run --secrets-dir one)' ]
]

{ #category : #support }
SystemTrustTest >> withKeys: someNames do: aBlock [
	"Evaluate aBlock with none of someNames taken, and destroy them again whatever happens."
	self needKeys.
	someNames do: [ :name | SystemTrust destroyKey: name ].
	^ [ aBlock value ] ensure: [ someNames do: [ :name | SystemTrust destroyKey: name ] ]
]

{ #category : #support }
SystemTrustTest >> withSecrets: someNames do: aBlock [
	"As withKeys:do:, of secrets."
	self needSecrets.
	someNames do: [ :name | SystemTrust destroySecret: name ].
	^ [ aBlock value ] ensure: [ someNames do: [ :name | SystemTrust destroySecret: name ] ]
]

{ #category : #support }
SystemTrustTest >> context [
	^ 'TESSERA-TS1:machine' asByteArray
]

{ #category : #support }
SystemTrustTest >> message [
	^ 'the canonical bytes of a record' asByteArray
]

{ #category : #support }
SystemTrustTest >> changed: aByteArray at: anIndex [
	"aByteArray with one bit of the byte at anIndex changed."
	| buffer |
	buffer := aByteArray asByteBuffer.
	buffer at: anIndex put: ((aByteArray at: anIndex) bitXor: 1).
	^ buffer asByteArray
]

{ #category : #tests }
SystemTrustTest >> testACompositePairSignsAndEveryPartCounts [
	"A signature holds for its message, its context and its key, and for no other: one bit of any part, of either half of the signature (ML-DSA's 3309 bytes, Ed25519's 64) or of the key makes it false; so does a part of another length."
	self withKeys: #('composite.pair') do: [
		| public signature check |
		public := SystemTrust generateKey: 'composite.pair' scheme: #composite.
		self assert: public size equals: 1984.
		self assert: (SystemTrust publicKeyOf: 'composite.pair') equals: public.
		signature := SystemTrust sign: self message context: self context with: 'composite.pair'.
		self assert: (signature isKindOf: ByteArray).
		self assert: signature size equals: 3373.
		check := [ :aSignature :aMessage :aContext :aKey |
			SystemTrust verify: aSignature of: aMessage context: aContext key: aKey scheme: #composite ].
		self assert: (check value: signature value: self message value: self context value: public).
		#(1 3309 3310 3373) do: [ :index |
			self deny: (check value: (self changed: signature at: index) value: self message value: self context value: public) ].
		#(1 1952 1953 1984) do: [ :index |
			self deny: (check value: signature value: self message value: self context value: (self changed: public at: index)) ].
		self deny: (check value: signature value: (self changed: self message at: 1) value: self context value: public).
		self deny: (check value: signature value: self message value: 'TESSERA-TS1:issuer' asByteArray value: public).
		self deny: (check value: signature value: self message value: #[] value: public).
		self deny: (check value: (signature copyFrom: 1 to: 3309) value: self message value: self context value: public).
		self deny: (check value: #[] value: self message value: self context value: public).
		self deny: (check value: signature value: self message value: self context value: (public copyFrom: 1 to: 1952)).
		self deny: (SystemTrust verify: signature of: self message context: self context key: public scheme: #root) ]
]

{ #category : #tests }
SystemTrustTest >> testOneHalfOfACompositeIsNoSignature [
	"TESSERA section 7.10: a composite accepted on one valid component is a broken variant. Two keys' signatures of one text, each half joined to the other's other half."
	self withKeys: #('half.a' 'half.b') do: [
		| public a b |
		public := SystemTrust generateKey: 'half.a' scheme: #composite.
		SystemTrust generateKey: 'half.b' scheme: #composite.
		a := SystemTrust sign: self message context: self context with: 'half.a'.
		b := SystemTrust sign: self message context: self context with: 'half.b'.
		{ (a copyFrom: 1 to: 3309), (b copyFrom: 3310 to: 3373).
			(b copyFrom: 1 to: 3309), (a copyFrom: 3310 to: 3373) } do: [ :mixed |
			self assert: mixed size equals: 3373.
			self deny: (SystemTrust verify: mixed of: self message context: self context key: public scheme: #composite) ].
		self assert: (SystemTrust verify: a of: self message context: self context key: public scheme: #composite) ]
]

{ #category : #tests }
SystemTrustTest >> testARootPairSigns [
	"SLH-DSA-SHA2-192s: a short key and a long signature, which holds for its own text alone."
	self withKeys: #('root.pair') do: [
		| public signature |
		public := SystemTrust generateKey: 'root.pair' scheme: #root.
		self assert: public size equals: 48.
		signature := SystemTrust sign: self message context: self context with: 'root.pair'.
		self assert: signature size equals: 16224.
		self assert: (SystemTrust verify: signature of: self message context: self context key: public scheme: #root).
		self deny: (SystemTrust verify: signature of: self message context: #[] key: public scheme: #root).
		self deny: (SystemTrust verify: signature of: self context context: self context key: public scheme: #root).
		self deny: (SystemTrust verify: (self changed: signature at: 9000) of: self message context: self context key: public scheme: #root) ]
]

{ #category : #tests }
SystemTrustTest >> testANameIsTakenOnceAndFreeAgainWhenDestroyed [
	"Nothing is overwritten: a second key of one name signals and leaves the first as it was. A destroyed key signs no more and its public key is nil; destroying it again is no error, and its name takes a new key."
	self withKeys: #('taken' 'taken.b') do: [
		| first |
		self assert: (SystemTrust publicKeyOf: 'taken') isNil.
		first := SystemTrust generateKey: 'taken' scheme: #composite.
		self should: [ SystemTrust generateKey: 'taken' scheme: #composite ] raise: SystemTrustError.
		self should: [ SystemTrust generateKey: 'taken' scheme: #root ] raise: SystemTrustError.
		self assert: (SystemTrust publicKeyOf: 'taken') equals: first.
		SystemTrust generateKey: 'taken.b' scheme: #composite.
		self assert: (SystemTrust keyNames select: [ :each | each startsWith: 'taken' ]) asArray equals: #('taken' 'taken.b') asArray.
		SystemTrust destroyKey: 'taken'.
		SystemTrust destroyKey: 'taken'.
		self assert: (SystemTrust publicKeyOf: 'taken') isNil.
		self should: [ SystemTrust sign: #[1] context: #[] with: 'taken' ] raise: SystemTrustError.
		self deny: (SystemTrust generateKey: 'taken' scheme: #composite) = first ]
]

{ #category : #tests }
SystemTrustTest >> testASignatureIsCheckedInsideATransactionAndNothingElse [
	"verify:of:context:key:scheme: is pure, so a turn checks inside its transaction; every operation on a key or a secret is an external effect, refused there before effect."
	self withKeys: #('atomic' 'atomic.b') do: [
		| public signature |
		public := SystemTrust generateKey: 'atomic' scheme: #composite.
		signature := SystemTrust sign: self message context: self context with: 'atomic'.
		self assert: (Transaction atomic: [
			SystemTrust verify: signature of: self message context: self context key: public scheme: #composite ]).
		self deny: (Transaction atomic: [
			SystemTrust verify: signature of: self context context: self context key: public scheme: #composite ]).
		{ [ SystemTrust generateKey: 'atomic.b' scheme: #composite ].
			[ SystemTrust publicKeyOf: 'atomic' ].
			[ SystemTrust sign: #[] context: #[] with: 'atomic' ].
			[ SystemTrust destroyKey: 'atomic' ].
			[ SystemTrust keyNames ].
			[ SystemTrust generateSecret: 'atomic' ].
			[ SystemTrust deriveSecret: 'atomic.b' from: 'atomic' info: #[1] ].
			[ SystemTrust macOf: #[] with: 'atomic' ].
			[ SystemTrust isMac: #[] of: #[] with: 'atomic' ].
			[ SystemTrust destroySecret: 'atomic' ] } do: [ :effect |
			self should: [ Transaction atomic: effect ] raise: TransactionEffectError ].
		self
			should: [ Transaction atomic: [ SystemTrust verify: signature of: nil context: #[] key: public scheme: #composite ] ]
			raise: SystemTrustError.
		self assert: (SystemTrust publicKeyOf: 'atomic') equals: public.
		self assert: (SystemTrust publicKeyOf: 'atomic.b') isNil ]
]

{ #category : #tests }
SystemTrustTest >> testAMachinesCodeIsItsIssuersToCheck [
	"R9.5: the issuer derives the secret of a machine and a number from its master, the machine holds the derived one, and the issuer checks the machine's code by the same info; another info, message or code does not match, nor a code cut short."
	self withSecrets: #('master' 'machine.3') do: [
		| info request code |
		info := 'machine 3, number 1' asByteArray.
		request := 'an enrollment request' asByteArray.
		SystemTrust generateSecret: 'master'.
		SystemTrust deriveSecret: 'machine.3' from: 'master' info: info.
		code := SystemTrust macOf: request with: 'machine.3'.
		self assert: code size equals: 48.
		self assert: (SystemTrust macOf: request with: 'master' info: info) equals: code.
		self assert: (SystemTrust isMac: code of: request with: 'master' info: info).
		self assert: (SystemTrust isMac: code of: request with: 'machine.3').
		self deny: (SystemTrust isMac: code of: request with: 'master').
		self deny: (SystemTrust isMac: code of: request with: 'master' info: 'machine 3, number 2' asByteArray).
		self deny: (SystemTrust isMac: code of: (self changed: request at: 1) with: 'machine.3').
		self deny: (SystemTrust isMac: (self changed: code at: 48) of: request with: 'machine.3').
		self deny: (SystemTrust isMac: (code copyFrom: 1 to: 47) of: request with: 'machine.3').
		self deny: (SystemTrust isMac: code, #[0] of: request with: 'machine.3').
		self deny: (SystemTrust isMac: #[] of: request with: 'machine.3').
		self should: [ SystemTrust generateSecret: 'master' ] raise: SystemTrustError.
		self should: [ SystemTrust deriveSecret: 'machine.3' from: 'master' info: info ] raise: SystemTrustError.
		self should: [ SystemTrust deriveSecret: 'machine.4' from: 'absent' info: info ] raise: SystemTrustError.
		self assert: (SystemTrust secretNames includes: 'machine.3').
		SystemTrust destroySecret: 'machine.3'.
		self deny: (SystemTrust secretNames includes: 'machine.3').
		self should: [ SystemTrust macOf: request with: 'machine.3' ] raise: SystemTrustError ]
]

{ #category : #tests }
SystemTrustTest >> testARefusedArgumentSignalsBeforeTheHostIsAsked [
	"Names that are none, a scheme that is neither, bytes that are no ByteArray or over their bound, and an info that names nothing. A context of 255 bytes and an empty message are taken."
	| long |
	long := ByteArray new: 256.
	{ ''. '.'. '..'. 'a/b'. '../a'. 'a b'. 'a+b'. nil. 42. #[97] } do: [ :name |
		self should: [ SystemTrust generateKey: name scheme: #composite ] raise: SystemTrustError.
		self should: [ SystemTrust publicKeyOf: name ] raise: SystemTrustError.
		self should: [ SystemTrust sign: #[] context: #[] with: name ] raise: SystemTrustError.
		self should: [ SystemTrust destroyKey: name ] raise: SystemTrustError.
		self should: [ SystemTrust generateSecret: name ] raise: SystemTrustError.
		self should: [ SystemTrust deriveSecret: name from: 'm' info: #[1] ] raise: SystemTrustError.
		self should: [ SystemTrust macOf: #[] with: name ] raise: SystemTrustError.
		self should: [ SystemTrust destroySecret: name ] raise: SystemTrustError ].
	{ #ed25519. nil. 1. 'composite' } do: [ :scheme |
		self should: [ SystemTrust generateKey: 'refused' scheme: scheme ] raise: SystemTrustError.
		self should: [ SystemTrust verify: #[] of: #[] context: #[] key: #[] scheme: scheme ] raise: SystemTrustError ].
	{ long. 'text'. nil } do: [ :context |
		self should: [ SystemTrust sign: #[] context: context with: 'refused' ] raise: SystemTrustError.
		self should: [ SystemTrust verify: #[] of: #[] context: context key: #[] scheme: #root ] raise: SystemTrustError ].
	{ ByteArray new: 1048577. 'text'. nil } do: [ :message |
		self should: [ SystemTrust sign: message context: #[] with: 'refused' ] raise: SystemTrustError.
		self should: [ SystemTrust verify: #[] of: message context: #[] key: #[] scheme: #composite ] raise: SystemTrustError ].
	{ #[]. nil. 'text'. ByteArray new: 4097 } do: [ :info |
		self should: [ SystemTrust macOf: #[] with: 'refused' info: info ] raise: SystemTrustError.
		self should: [ SystemTrust isMac: #[] of: #[] with: 'refused' info: info ] raise: SystemTrustError.
		self should: [ SystemTrust deriveSecret: 'refused.b' from: 'refused' info: info ] raise: SystemTrustError ].
	self should: [ SystemTrust verify: nil of: #[] context: #[] key: #[] scheme: #root ] raise: SystemTrustError.
	self should: [ SystemTrust verify: #[] of: #[] context: #[] key: 'key' scheme: #root ] raise: SystemTrustError.
	self deny: (SystemTrust verify: #[] of: #[] context: (long copyFrom: 1 to: 255) key: #[] scheme: #root)
]

{ #category : #tests }
SystemTrustTest >> testAnErrorNamesTheKeyAndNothingItHolds [
	"The text names the operation and the key's name, and no path."
	self withKeys: #('named') do: [
		| text |
		text := [ SystemTrust sign: 'private words' asByteArray context: #[] with: 'named'. '' ]
			on: SystemTrustError do: [ :error | error return: error messageText ].
		self assert: (text includesSubstring: '''named''').
		self deny: (text includesSubstring: 'private words').
		self deny: (text includesSubstring: '/') ]
]
