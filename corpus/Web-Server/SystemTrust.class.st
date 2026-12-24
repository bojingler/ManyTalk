"The trust suite TS-1 of the branch TESSERA (ADR-T01 F row H8; slice tessera-hood-trust; TESSERA section 6.5, edition 16's R9): signatures, the codes of an enrollment, and the private keys and secrets under them, which I use by name and never see. The algorithms and the keys are the host's (crates/mt-trust) behind the primitives trustKeyGenerate to trustVerify (PRIMITIVES.md); records, contexts, roles, openings and enrollment are TESSERA's own code over me.

Two schemes, named by a Symbol. #composite signs for machines and issuers: ML-DSA-65 with Ed25519 as RFC 10073's id-MLDSA65-Ed25519-SHA512, a public key of 1984 bytes and a signature of 3373, both halves of which must hold. #root signs for the trust root alone: SLH-DSA-SHA2-192s (FIPS 205), 48 bytes and 16224; a signature takes about a quarter of a second to make. A key has one scheme for its life. Every signature is made and checked with a context, a ByteArray of at most 255 bytes that says what kind of statement is signed (section 6.5.1), over a message of at most 1 MiB; neither is hashed or shortened by the caller.

Checking a signature needs no key of this process: verify:of:context:key:scheme: is a pure function under every command, inside a transaction too. Everything else needs a directory that manytalk run grants when the process starts — --keys-dir <dir> the key pairs (hasKeys), --secrets-dir <dir> the enrollment secrets (hasSecrets) — or manytalk test, which grants every run scratch ones; every other command grants neither. Those operations run on the blocking pool, so that a signature holds up no other process, and are external effects, refused inside a transaction before effect (section 16.6).

A name is 1 to 128 ASCII letters, digits, '.', '_' and '-', neither '.' nor '..'; names that differ in case alone are one key on macOS's and Windows' file systems. A new key takes a free name: nothing is overwritten. No operation answers a private key or a secret; an operator carries one to another machine as its file. A key file is not encrypted by ManyTalk (SECURITY.md).

A secret is 48 random bytes. An issuer keeps one master secret and derives from it, by HKDF over SHA-384 and an info that names the machine and the number (R9.5), the secret of each enrollment; the machine holds the derived one. A code is HMAC-SHA-384 over a message, 48 bytes, compared in constant time and never truncated.

An argument refused, or an operation the host refuses or cannot perform, signals SystemTrustError."
Class {
	#name : #SystemTrust,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #limits }
SystemTrust class >> maxContextSize [
	"The longest context of a signature, in bytes (FIPS 204, FIPS 205, RFC 10073)."
	^ 255
]

{ #category : #limits }
SystemTrust class >> maxMessageSize [
	"The longest message signed, checked or coded, in bytes: 1 MiB."
	^ 1048576
]

{ #category : #limits }
SystemTrust class >> maxInfoSize [
	"The longest info a secret is derived by, in bytes."
	^ 4096
]

{ #category : #checking }
SystemTrust class >> isValidName: anObject [
	"Whether anObject may name a key or a secret: a String by the rule of a data path's name."
	^ anObject isString and: [ SystemData isValidName: anObject ]
]

{ #category : #checking }
SystemTrust class >> checkName: aName for: anOperation [
	"aName, when it may name a key; else SystemTrustError naming anOperation, before the host is asked."
	(self isValidName: aName) ifTrue: [ ^ aName ].
	^ SystemTrustError signal: 'cannot ', anOperation, ': the name of a key or a secret is a String of 1 to 128 ASCII letters, digits, ., _ and -, and neither . nor ..'
]

{ #category : #checking }
SystemTrust class >> checkBytes: anObject named: aName from: aLeast to: aMost for: anOperation [
	"anObject, when it is a ByteArray of aLeast to aMost bytes; else SystemTrustError naming aName and anOperation."
	((anObject isKindOf: ByteArray) and: [ anObject size >= aLeast and: [ anObject size <= aMost ] ]) ifTrue: [ ^ anObject ].
	^ SystemTrustError signal: 'cannot ', anOperation, ': ', aName, ' must be a ByteArray of ', aLeast printString, ' to ', aMost printString, ' bytes'
]

{ #category : #checking }
SystemTrust class >> checkMessage: aByteArray for: anOperation [
	^ self checkBytes: aByteArray named: 'the message' from: 0 to: self maxMessageSize for: anOperation
]

{ #category : #checking }
SystemTrust class >> checkContext: aByteArray for: anOperation [
	^ self checkBytes: aByteArray named: 'the context' from: 0 to: self maxContextSize for: anOperation
]

{ #category : #checking }
SystemTrust class >> checkInfo: aByteArray for: anOperation [
	"An info names a machine and a number, so an empty one, which would name every one of them, is refused, as nil is."
	^ self checkBytes: aByteArray named: 'the info' from: 1 to: self maxInfoSize for: anOperation
]

{ #category : #checking }
SystemTrust class >> kindOf: aScheme for: anOperation [
	"The number the primitives know aScheme by; SystemTrustError for anything but the two."
	aScheme == #composite ifTrue: [ ^ 1 ].
	aScheme == #root ifTrue: [ ^ 2 ].
	^ SystemTrustError signal: 'cannot ', anOperation, ': the scheme must be #composite or #root'
]

{ #category : #primitives }
SystemTrust class >> failed: anOperation key: aName [
	"The error of a primitive on a key pair that the host refused or could not perform; its reason does not reach the image (PRIMITIVES.md, Failure), so the text names what it may be."
	^ SystemTrustError signal: 'cannot ', anOperation, ' ', aName printString, ': no directory of keys is granted (manytalk run --keys-dir <dir> grants one, manytalk test a scratch one), or the host refused it (no key of that name, or one where a new one was to be made; a file that is damaged or holds no key pair) or failed'
]

{ #category : #primitives }
SystemTrust class >> failed: anOperation secret: aName [
	"As failed:key:, of a primitive on a secret."
	^ SystemTrustError signal: 'cannot ', anOperation, ' ', aName printString, ': no directory of secrets is granted (manytalk run --secrets-dir <dir> grants one, manytalk test a scratch one), or the host refused it (no secret of that name, or one where a new one was to be made; a file that is damaged or holds no secret) or failed'
]

{ #category : #primitives }
SystemTrust class >> primGenerateKey: aName kind: anInteger [
	"trustKeyGenerate: the public key of a new pair, 1 a composite and 2 a root one."
	<primitive: #trustKeyGenerate>
	^ self failed: 'generate the key' key: aName
]

{ #category : #primitives }
SystemTrust class >> primPublicKeyOf: aName [
	"trustKeyPublic: the public key, or nil."
	<primitive: #trustKeyPublic>
	^ self failed: 'read the public key of' key: aName
]

{ #category : #primitives }
SystemTrust class >> primDestroy: anInteger name: aName [
	"trustKeyDestroy: remove the file of a name from the directory of keys (1) or of secrets (2)."
	<primitive: #trustKeyDestroy>
	^ anInteger = 1
		ifTrue: [ self failed: 'destroy the key' key: aName ]
		ifFalse: [ self failed: 'destroy the secret' secret: aName ]
]

{ #category : #primitives }
SystemTrust class >> primNames: anInteger [
	"trustKeyNames: a ByteArray of one line per name of the directory of keys (1) or of secrets (2), sorted bytewise."
	<primitive: #trustKeyNames>
	^ SystemTrustError signal: 'cannot list the ', (anInteger = 1 ifTrue: [ 'keys: manytalk run --keys-dir <dir>' ] ifFalse: [ 'secrets: manytalk run --secrets-dir <dir>' ]), ' grants a directory of them, manytalk test a scratch one, or the host failed'
]

{ #category : #primitives }
SystemTrust class >> primSign: aName context: aContext message: aByteArray [
	"trustSign: the signature by the scheme of the pair."
	<primitive: #trustSign>
	^ self failed: 'sign with the key' key: aName
]

{ #category : #primitives }
SystemTrust class >> primVerify: anInteger key: aPublicKey context: aContext message: aByteArray signature: aSignature [
	"trustVerify: true or false, by the scheme of the kind 1 or 2; pure."
	<primitive: #trustVerify>
	^ SystemTrustError signal: 'cannot check a signature: the key and the signature must be ByteArrays, and the image''s host must have the trust suite'
]

{ #category : #primitives }
SystemTrust class >> primMac: aName info: anInfo message: aByteArray [
	"trustMac: 48 bytes, by the secret aName or, with an info that is not nil, by the one derived from it."
	<primitive: #trustMac>
	^ self failed: 'make a code with the secret' secret: aName
]

{ #category : #primitives }
SystemTrust class >> primMacMatches: aName info: anInfo message: aByteArray mac: aMac [
	"trustMacMatches: 1 when aMac is that code, 0 when it is not."
	<primitive: #trustMacMatches>
	^ self failed: 'check a code with the secret' secret: aName
]

{ #category : #primitives }
SystemTrust class >> primGenerateSecret: aName [
	"trustSecretGenerate: 48 random bytes under a new name."
	<primitive: #trustSecretGenerate>
	^ self failed: 'generate the secret' secret: aName
]

{ #category : #primitives }
SystemTrust class >> primDeriveSecret: aMasterName info: anInfo name: aName [
	"trustSecretDerive: the secret anInfo names of aMasterName's, under a new name."
	<primitive: #trustSecretDerive>
	^ self failed: 'derive a secret from the secret' secret: aMasterName
]

{ #category : #keys }
SystemTrust class >> generateKey: aName scheme: aScheme [
	"Make a key pair of aScheme, #composite or #root, from fresh entropy under the new name aName, and answer its public key once the pair is on the disk. SystemTrustError when the name is taken: nothing is overwritten."
	self checkName: aName for: 'generate a key'.
	^ self primGenerateKey: aName kind: (self kindOf: aScheme for: 'generate a key')
]

{ #category : #keys }
SystemTrust class >> publicKeyOf: aName [
	"The public key of the pair aName, or nil when there is none."
	^ self primPublicKeyOf: (self checkName: aName for: 'read a public key')
]

{ #category : #keys }
SystemTrust class >> sign: aByteArray context: aContext with: aName [
	"The signature of aByteArray with aContext by the pair aName, of the pair's own scheme. Two signatures of one message differ: signing is hedged with fresh entropy."
	self checkName: aName for: 'sign'.
	self checkContext: aContext for: 'sign'.
	self checkMessage: aByteArray for: 'sign'.
	^ self primSign: aName context: aContext message: aByteArray
]

{ #category : #keys }
SystemTrust class >> destroyKey: aName [
	"Remove the pair aName, after a rotation (R9.6) or before a departure (section 6.5.3): no operation finds it any more. That none is there is no error. What the disk keeps of a removed file is out of reach."
	self primDestroy: 1 name: (self checkName: aName for: 'destroy a key')
]

{ #category : #keys }
SystemTrust class >> keyNames [
	"The names in the directory of key pairs, an Array sorted bytewise."
	^ self linesOf: (self primNames: 1)
]

{ #category : #signatures }
SystemTrust class >> verify: aSignature of: aByteArray context: aContext key: aPublicKey scheme: aScheme [
	"Whether aSignature is one of aByteArray with aContext under aPublicKey, by aScheme: false for a wrong or a malformed signature or key, of another length too. Pure: no key of this process is used and no directory needed, and it runs inside a transaction."
	| kind |
	kind := self kindOf: aScheme for: 'check a signature'.
	self checkContext: aContext for: 'check a signature'.
	self checkMessage: aByteArray for: 'check a signature'.
	^ self primVerify: kind key: aPublicKey context: aContext message: aByteArray signature: aSignature
]

{ #category : #secrets }
SystemTrust class >> generateSecret: aName [
	"Make a secret of 48 random bytes under the new name aName: an issuer's master secret."
	self primGenerateSecret: (self checkName: aName for: 'generate a secret')
]

{ #category : #secrets }
SystemTrust class >> deriveSecret: aName from: aMasterName info: anInfo [
	"Derive the secret that anInfo, a ByteArray, names from the master secret aMasterName (R9.5) and keep it under the new name aName, for an operator to carry its file to its machine."
	self checkName: aName for: 'derive a secret'.
	self checkName: aMasterName for: 'derive a secret'.
	self checkInfo: anInfo for: 'derive a secret'.
	self primDeriveSecret: aMasterName info: anInfo name: aName
]

{ #category : #secrets }
SystemTrust class >> macOf: aByteArray with: aName [
	"The code of aByteArray under the secret aName: 48 bytes."
	self checkName: aName for: 'make a code'.
	self checkMessage: aByteArray for: 'make a code'.
	^ self primMac: aName info: nil message: aByteArray
]

{ #category : #secrets }
SystemTrust class >> macOf: aByteArray with: aMasterName info: anInfo [
	"The code of aByteArray under the secret that anInfo names of the master secret aMasterName, which is derived for this code and kept nowhere."
	self checkName: aMasterName for: 'make a code'.
	self checkInfo: anInfo for: 'make a code'.
	self checkMessage: aByteArray for: 'make a code'.
	^ self primMac: aMasterName info: anInfo message: aByteArray
]

{ #category : #secrets }
SystemTrust class >> isMac: aMac of: aByteArray with: aName [
	"Whether aMac is macOf: aByteArray with: aName, compared in constant time; one of another length is not."
	self checkName: aName for: 'check a code'.
	self checkMessage: aByteArray for: 'check a code'.
	^ (self primMacMatches: aName info: nil message: aByteArray mac: aMac) = 1
]

{ #category : #secrets }
SystemTrust class >> isMac: aMac of: aByteArray with: aMasterName info: anInfo [
	"Whether aMac is macOf: aByteArray with: aMasterName info: anInfo, compared in constant time; one of another length is not."
	self checkName: aMasterName for: 'check a code'.
	self checkInfo: anInfo for: 'check a code'.
	self checkMessage: aByteArray for: 'check a code'.
	^ (self primMacMatches: aMasterName info: anInfo message: aByteArray mac: aMac) = 1
]

{ #category : #secrets }
SystemTrust class >> destroySecret: aName [
	"Remove the secret aName, as destroyKey: does a pair: a machine's when it departs or is provisioned again (section 6.5.3). An enrolled machine keeps its secret: it enrolls again on it once its credential has fallen below the floor."
	self primDestroy: 2 name: (self checkName: aName for: 'destroy a secret')
]

{ #category : #secrets }
SystemTrust class >> secretNames [
	"The names in the directory of secrets, an Array sorted bytewise."
	^ self linesOf: (self primNames: 2)
]

{ #category : #testing }
SystemTrust class >> hasKeys [
	"Whether this process has a directory of key pairs: manytalk run --keys-dir, or a manytalk test run's scratch one."
	^ [ self primNames: 1. true ] on: SystemTrustError do: [ :error | error return: false ]
]

{ #category : #testing }
SystemTrust class >> hasSecrets [
	"Whether this process has a directory of secrets: manytalk run --secrets-dir, or a manytalk test run's scratch one."
	^ [ self primNames: 2. true ] on: SystemTrustError do: [ :error | error return: false ]
]

{ #category : #private }
SystemTrust class >> linesOf: aByteArray [
	^ aByteArray asString substrings: (String with: Character lf)
]
