"I am signalled when code goes to an instance variable that a change of its class has removed (section 28.3). A method goes on that was running when the class changed. It still reaches the other variables of its receiver, whatever they are called now. Where it reaches the removed one, I am signalled before anything is read or stored, also when the class has got another variable of that name since. A method that is called after the change is the changed class's, and never signals me."
Class {
	#name : #FieldRemoved,
	#superclass : #Error,
	#escapeSchema : { #tag : #FieldRemoved, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
