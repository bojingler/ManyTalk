"I am signalled when code goes to an instance variable that its class has no more (section 28.3). A method goes on that was running when a change of its class removed the variable. It still reaches the other variables of its receiver, by name. Where it reaches the removed one, I am signalled before anything is read or stored. A method that is called after the change is the changed class's, and never signals me."
Class {
	#name : #FieldRemoved,
	#superclass : #Error,
	#escapeSchema : { #tag : #FieldRemoved, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
