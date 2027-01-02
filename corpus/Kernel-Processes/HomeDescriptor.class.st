"What a process learns of the home of a block that is not its own (spec §6.8.8, §6.8.11): the method that the block is written in. Context >> home and
BlockClosure >> home answer me where there is no context to show: in the body of a future, a task, a fork or a parallel callback and of a safe callable,
and for a block that another process has made. I am a value and give no access: no receiver, no variable, no sender, and no way to return there."
Class {
	#name : #HomeDescriptor,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #className, #selector, #depth, #hasNonLocalReturn ],
	#category : 'Kernel-Processes'
}

{ #category : #'instance creation' }
HomeDescriptor class >> ofBlock: aCompiledBlock [
	"The home of a block with this code."
	^ self fromFields: (Array withAll: aCompiledBlock captureManifest homeDescriptor)
]

{ #category : #accessing }
HomeDescriptor >> className [
	"The name of the class whose method it is, a Symbol: #Account or #'Account class'."
	^ className
]

{ #category : #accessing }
HomeDescriptor >> selector [
	^ selector
]

{ #category : #accessing }
HomeDescriptor >> depth [
	"How deep the block is nested: 1 for one that is written directly in the method."
	^ depth
]

{ #category : #accessing }
HomeDescriptor >> hasNonLocalReturn [
	"Whether a ^ stands in the block or in one of its blocks. In another process it signals CannotReturn."
	^ hasNonLocalReturn
]

{ #category : #printing }
HomeDescriptor >> printOn: aStream [
	aStream
		nextPutAll: 'the home ';
		nextPutAll: className;
		nextPutAll: '>>';
		nextPutAll: selector
]
