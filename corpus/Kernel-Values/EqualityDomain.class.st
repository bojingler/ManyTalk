"I am the read-only reflective description of an equality domain (spec §1.7.2, §1.8): a fresh
nominal domain for every ordinary concrete value declaration, or one of the privileged
exceptional domains installed by the runtime (#numeric, #text, #symbol, #bytes, #character).

Domain identity is object identity: two values are comparable exactly when their descriptors
answer the same EqualityDomain. Two independently declared value classes never share a nominal
domain, even when their fields match (§1.7.2). I am immutable-content; possession of me grants no
registration authority (§1.8.1)."
Class {
	#name : #EqualityDomain,
	#superclass : #IdentityObject,
	#instVars : [ 'name', 'kind', 'version' ],
	#category : 'Kernel-Values'
}

{ #category : #accessing }
EqualityDomain >> name [
	^ name
]

{ #category : #accessing }
EqualityDomain >> kind [
	"#nominal or #privileged"
	^ kind
]

{ #category : #accessing }
EqualityDomain >> version [
	"The semantic descriptor version of a privileged domain (§1.8.2); 1 for nominal domains."
	^ version
]

{ #category : #testing }
EqualityDomain >> isNominal [
	^ kind == #nominal
]

{ #category : #testing }
EqualityDomain >> isPrivileged [
	^ kind == #privileged
]

{ #category : #printing }
EqualityDomain >> printOn: aStream [
	aStream nextPutAll: 'EqualityDomain('; print: name; space; print: kind; nextPut: $)
]
